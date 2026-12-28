//! The real [`Host`]: requests go through the HTTP pipeline (scripts, variables, cookies,
//! history) and scripts through the QuickJS sandbox (plan 13 §4).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use super::check::Sent;
use super::data::{read_rows, Row};
use super::runner::{Host, ScriptDone};
use super::types::RunEvent;
use crate::engine::http::host_check::{written_in_reach, Blocked};
use crate::engine::http::mask::mask_secrets;
use crate::engine::http::script_bridge::{read_capped, ChainRunner};
use crate::engine::http::script_map::scopes_after;
use crate::engine::http::scripted::{run_send_tracked, SendDeps};
use crate::script::{
    Layers, Limits, Redactor, Script, ScriptContext, ScriptPhase, ScriptRequest, ScriptResponse,
};
use crate::store::types::{RequestContent, RequestKind, RequestLocation};
use crate::vars::scopes::Scopes;

/// Sends the events of a run somewhere (the webview).
pub type Emit = Box<dyn Fn(RunEvent) + Send + Sync>;

/// The collection a run belongs to.
pub struct CollectionRef {
    pub id: String,
    /// The collection's folder: data files are read from inside it.
    pub root: PathBuf,
}

pub struct EngineHost<'a> {
    pub deps: SendDeps<'a>,
    pub collection_id: String,
    /// The collection's folder: data files are read from inside it.
    pub root: PathBuf,
    /// Raised by `cancel_journey`.
    pub cancel: Arc<AtomicBool>,
    /// Secret values of the collection's variables: hidden in everything an event carries.
    pub secrets: Vec<String>,
    /// Scripts of a cloned collection do not run until the user trusts it.
    pub scripts_trusted: bool,
    pub emit: Emit,
    /// The request or script in flight, shared with `cancel_journey`.
    current: Arc<Mutex<Option<String>>>,
    /// Secret values the sends found beyond `secrets` (folder and request variables, secrets
    /// a script wrote); masked from then on.
    learned: Mutex<Vec<String>>,
    blocked: Blocked,
}

impl<'a> EngineHost<'a> {
    pub fn new(
        deps: SendDeps<'a>,
        collection: CollectionRef,
        cancel: Arc<AtomicBool>,
        current: Arc<Mutex<Option<String>>>,
        secrets: Vec<String>,
        scripts_trusted: bool,
        emit: Emit,
    ) -> Self {
        Self {
            deps,
            collection_id: collection.id,
            root: collection.root,
            cancel,
            secrets,
            scripts_trusted,
            emit,
            current,
            learned: Mutex::new(Vec::new()),
            blocked: Blocked::default(),
        }
    }

    /// Hosts that the run was not allowed to send a secret to.
    pub fn unapproved_hosts(&self) -> Vec<String> {
        self.blocked.hosts()
    }

    fn location(&self, path: &str) -> RequestLocation {
        RequestLocation::Collection {
            collection_id: self.collection_id.clone(),
            path: path.to_string(),
        }
    }

    fn set_current(&self, id: Option<String>) {
        *self.current.lock().unwrap_or_else(PoisonError::into_inner) = id;
    }

    fn redactor(&self) -> Redactor {
        let mut secrets = self.secrets.clone();
        secrets.extend(
            self.learned
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .cloned(),
        );
        Arc::new(move |text: &str| {
            let refs: Vec<&str> = secrets.iter().map(String::as_str).collect();
            mask_secrets(text, &refs)
        })
    }

    fn read_content(&self, location: &RequestLocation) -> Result<RequestContent, String> {
        let doc = self
            .deps
            .store
            .lock_store()
            .read_request(location)
            .map_err(|error| error.message)?;
        match doc.content.kind {
            RequestKind::Http | RequestKind::Graphql | RequestKind::Soap => Ok(doc.content),
            _ => Err("A journey can run HTTP, GraphQL and SOAP requests.".into()),
        }
    }
}

impl Host for EngineHost<'_> {
    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    async fn sleep(&self, ms: u32) {
        let step = Duration::from_millis(50);
        let mut left = Duration::from_millis(u64::from(ms));
        while !left.is_zero() && !self.cancelled() {
            let wait = left.min(step);
            tokio::time::sleep(wait).await;
            left -= wait;
        }
    }

    async fn send(
        &self,
        request: &str,
        _node_id: &str,
        vars: &BTreeMap<String, String>,
    ) -> Result<Sent, String> {
        let location = self.location(request);
        let content = self.read_content(&location)?;
        let id = uuid::Uuid::new_v4().to_string();
        self.set_current(Some(id.clone()));
        let mut seen = Vec::new();
        let outcome = run_send_tracked(&self.deps, &id, &location, &content, vars, &mut seen).await;
        self.set_current(None);
        self.learned
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(seen);
        let outcome = outcome.map_err(|error| {
            self.blocked.note(&error);
            (self.redactor())(&error.message)
        })?;
        let failed = |why: &str| {
            let lines = std::iter::once(why).chain(outcome.notices.iter().map(String::as_str));
            (self.redactor())(&lines.collect::<Vec<_>>().join(" "))
        };
        if let Some(error) = &outcome.error {
            self.blocked.note(error);
            return Err(failed(&error.message));
        }
        let Some(meta) = outcome.meta else {
            let why = outcome
                .scripts
                .iter()
                .find_map(|report| report.error.as_ref().map(|error| error.message.clone()))
                .unwrap_or_else(|| "A script stopped the request.".into());
            return Err(failed(&why));
        };
        let body = match self.deps.engine.body_file(&id) {
            Ok(path) => read_capped(&path).await,
            Err(_) => Vec::new(),
        };
        Ok(Sent {
            status: meta.status,
            headers: meta
                .headers
                .iter()
                .map(|header| (header.name.clone(), header.value.clone()))
                .collect(),
            body: String::from_utf8_lossy(&body).into_owned(),
            notices: outcome.notices,
        })
    }

    async fn script(
        &self,
        source: &str,
        vars: &BTreeMap<String, String>,
        last: Option<&Sent>,
    ) -> Result<ScriptDone, String> {
        if !self.scripts_trusted {
            return Err(
                "Scripts of this collection do not run until you trust it (collection menu, Trust scripts…)."
                    .into(),
            );
        }
        let (unapproved, hosts) = {
            let store = self.deps.store.lock_store();
            (store.approvals().load(), store.host_approvals().load())
        };
        if unapproved.blocks(source) {
            return Err("This script did not run: you have not approved it, or Papan cannot read which scripts are approved.".into());
        }
        let id = uuid::Uuid::new_v4().to_string();
        let run = self.deps.engine.script_run(&id);
        self.set_current(Some(id));
        let location = self.location("");
        let draft = RequestContent::default();
        let mut layers = Layers::default();
        layers.runtime.values.clone_from(vars);
        let mut context = ScriptContext::new(layers, ScriptRequest::default());
        let readable = scopes_after(&Scopes::default(), &context);
        let runner = ChainRunner {
            engine: self.deps.engine,
            location: &location,
            draft: &draft,
            cancel: run.flag.clone(),
            redactor: self.redactor(),
            secrets: self.secrets.clone(),
            written_in_reach: written_in_reach(&hosts, &draft, &readable),
            hosts,
            blocked: Blocked::default(),
            strays: run.strays.clone(),
            limits: Limits::default(),
        };
        context.response = last.map(|sent| ScriptResponse {
            code: u32::from(sent.status),
            status: String::new(),
            headers: sent.headers.clone(),
            body: sent.body.clone(),
            response_time_ms: 0,
        });
        let scripts = vec![Script::new("journey", source)];
        let (after, report) = runner
            .run(ScriptPhase::PostResponse, scripts, context)
            .await;
        self.set_current(None);
        if let Some(error) = runner.blocked.error() {
            self.blocked.note(&error);
            return Err(error.message);
        }
        if let Some(error) = report.error {
            return Err((self.redactor())(&error.message));
        }
        Ok(ScriptDone {
            vars: after.layers.runtime.values,
            console: report.console.into_iter().map(|line| line.text).collect(),
        })
    }

    fn rows(&self, file: &str) -> Result<Vec<Row>, String> {
        read_rows(&self.root, file)
    }

    fn emit(&self, event: RunEvent) {
        (self.emit)(event);
    }

    fn mask(&self, text: &str) -> String {
        (self.redactor())(text)
    }
}
