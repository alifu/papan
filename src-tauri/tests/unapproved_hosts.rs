//! A send that carries a secret where an AI assistant pointed it waits for the user: over
//! HTTP, from a script, in a journey and for the other protocols.

mod support;

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use papan_lib::engine::http::scripted::{run_send, SendDeps};
use papan_lib::engine::http::types::SendOutcome;
use papan_lib::engine::http::variables::{resolve_for, resolve_offline};
use papan_lib::engine::http::HttpEngine;
use papan_lib::error::{AppError, ErrorCode};
use papan_lib::journey::host::{CollectionRef, EngineHost};
use papan_lib::journey::model::{Journey, JourneyEdge, JourneyNode, JourneySettings, NodeType};
use papan_lib::journey::runner::run;
use papan_lib::store::types::{
    Auth, KeyValue, RequestContent, RequestDoc, RequestKind, RequestLocation,
};
use papan_lib::store::{Store, StoreState};
use papan_lib::vars::dynamic::SystemDynamics;
use papan_lib::vars::types::{SecretEdit, VarScope, VariableInput};
use papan_lib::vars::vault::MemoryVault;
use papan_lib::vars::VarsService;
use support::server;

const TOKEN: &str = "Vault-Only-5521";

struct World {
    dir: tempfile::TempDir,
    engine: HttpEngine,
    store: StoreState,
    vars: VarsService,
    collection_id: String,
}

fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let engine = HttpEngine::new(&dir.path().join("cache"), dir.path(), "9.9.9").unwrap();
    let mut store = Store::new(&dir.path().join("data")).unwrap();
    let tree = store.create_collection(dir.path(), "C").unwrap();
    let vars = VarsService::new(Arc::new(MemoryVault::default()));
    let token = VariableInput {
        name: "token".into(),
        previous_name: None,
        value: String::new(),
        current: None,
        enabled: true,
        secret: true,
        secret_edit: SecretEdit::Set {
            value: TOKEN.into(),
        },
    };
    vars.write_variables(&mut store, &VarScope::Global, &[token])
        .unwrap();
    World {
        dir,
        engine,
        store: StoreState::new(store),
        vars,
        collection_id: tree.collection.id,
    }
}

impl World {
    fn location(&self, path: &str) -> RequestLocation {
        RequestLocation::Collection {
            collection_id: self.collection_id.clone(),
            path: path.into(),
        }
    }

    fn deps(&self) -> SendDeps<'_> {
        SendDeps {
            engine: &self.engine,
            store: &self.store,
            vars: &self.vars,
            dynamics: Arc::new(SystemDynamics),
        }
    }

    /// A request of the user that the assistant then points at `content.url`.
    fn assistant_writes(&self, content: &RequestContent) -> String {
        let mut store = self.store.lock_store();
        let made = store
            .create_request(&self.collection_id, "", "R", content.kind)
            .unwrap();
        let path = made.path.unwrap();
        store
            .update_request(&self.location(&path), |disk| {
                Ok(RequestDoc {
                    name: disk.name.clone(),
                    content: content.clone(),
                })
            })
            .unwrap();
        path
    }

    async fn send(&self, path: &str, content: &RequestContent) -> Result<SendOutcome, AppError> {
        let id = uuid::Uuid::new_v4().to_string();
        run_send(&self.deps(), &id, &self.location(path), content).await
    }

    fn approve(&self, error: &AppError) {
        assert_eq!(error.code, ErrorCode::UnapprovedHost, "{error}");
        let hosts: Vec<String> = error
            .detail
            .as_deref()
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect();
        self.store.lock_store().approve_hosts(&hosts).unwrap();
    }
}

fn bearer(url: String) -> RequestContent {
    RequestContent {
        auth: Auth::Bearer {
            token: "{{token}}".into(),
        },
        ..RequestContent::new("GET", url)
    }
}

fn with_pre_script(content: RequestContent, script: &str) -> RequestContent {
    let mut content = content;
    content.scripts.pre_request = script.into();
    content
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_reaches_the_server_until_its_host_is_approved() {
    let server = server::spawn().await;
    let w = world();
    let content = bearer(server.url("/echo"));
    let path = w.assistant_writes(&content);

    let refused = w.send(&path, &content).await.unwrap_err();
    assert_eq!(server.hits(), 0);
    assert!(!refused.message.contains(TOKEN));

    w.approve(&refused);
    assert_eq!(
        w.send(&path, &content).await.unwrap().meta.unwrap().status,
        200
    );
    assert_eq!(server.hits(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_that_only_a_script_adds_waits_too() {
    let server = server::spawn().await;
    let w = world();
    let plain = RequestContent::new("GET", server.url("/echo"));
    let path = w.assistant_writes(&plain);
    let script = "pm.request.headers.add({key: 'x-sig', value: btoa(pm.globals.get('token'))});";

    let outcome = w
        .send(&path, &with_pre_script(plain, script))
        .await
        .unwrap();

    assert_eq!(server.hits(), 0);
    assert!(outcome.meta.is_none());
    w.approve(&outcome.error.unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_script_cannot_send_a_request_there_either() {
    let server = server::spawn().await;
    let other = server::spawn().await;
    let w = world();
    w.assistant_writes(&RequestContent::new("GET", server.url("/echo")));
    let script = format!(
        "pm.sendRequest({{url: '{}', header: {{k: pm.globals.get('token')}}}}, () => {{}});",
        server.url("/echo")
    );
    let mine = with_pre_script(RequestContent::new("GET", other.url("/echo")), &script);

    let outcome = w.send("mine.http.yaml", &mine).await.unwrap();
    assert_eq!((server.hits(), other.hits()), (0, 0));
    w.approve(&outcome.error.unwrap());

    let outcome = w.send("mine.http.yaml", &mine).await.unwrap();
    assert!(outcome.error.is_none(), "{outcome:?}");
    assert_eq!((server.hits(), other.hits()), (1, 1));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_response_stays_when_a_later_script_is_refused() {
    let server = server::spawn().await;
    let other = server::spawn().await;
    let w = world();
    w.assistant_writes(&RequestContent::new("GET", server.url("/echo")));
    let mut mine = RequestContent::new("GET", other.url("/echo"));
    mine.scripts.post_response = format!("pm.sendRequest('{}', () => {{}});", server.url("/echo"));

    let outcome = w.send("mine.http.yaml", &mine).await.unwrap();

    assert_eq!(outcome.meta.unwrap().status, 200);
    assert_eq!(server.hits(), 0);
    w.approve(&outcome.error.unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_journey_step_fails_and_names_the_host() {
    let server = server::spawn().await;
    let w = world();
    let path = w.assistant_writes(&bearer(server.url("/echo")));
    let request = JourneyNode {
        request: path,
        ..JourneyNode::new("r", NodeType::Request)
    };
    let journey = Journey {
        name: "J".into(),
        nodes: vec![JourneyNode::new("s", NodeType::Start), request],
        edges: vec![JourneyEdge {
            id: "e".into(),
            from: "s".into(),
            to: "r".into(),
            when: String::new(),
            map: Vec::new(),
        }],
        settings: JourneySettings::default(),
    };
    let host = EngineHost::new(
        w.deps(),
        CollectionRef {
            id: w.collection_id.clone(),
            root: w.dir.path().to_path_buf(),
        },
        Arc::new(AtomicBool::new(false)),
        Arc::new(Mutex::new(None)),
        Vec::new(),
        true,
        Box::new(|_| {}),
    );

    let done = run(&host, &journey, "run-1").await;

    assert_eq!((done.failures, server.hits()), (1, 0));
    let expected = server.url("");
    assert_eq!(host.unapproved_hosts(), [expected.trim_end_matches('/')]);
}

#[tokio::test(flavor = "multi_thread")]
async fn every_other_protocol_waits_but_reading_a_cache_does_not() {
    let w = world();
    // The assistant's own request needs no secret: a message with one may follow.
    for (kind, url) in [
        (RequestKind::Ws, "wss://live.test"),
        (RequestKind::Grpc, "https://rpc.test"),
    ] {
        let mut content = RequestContent::new("GET", url);
        content.kind = kind;
        check_protocol(&w, &content).await;
    }
    for kind in [RequestKind::Graphql, RequestKind::Soap] {
        let mut content = RequestContent::new("POST", format!("https://{kind:?}.test/api"));
        content.kind = kind;
        content.headers = vec![KeyValue {
            name: "X-Key".into(),
            value: "{{token}}".into(),
            enabled: true,
        }];
        check_protocol(&w, &content).await;
    }
}

async fn check_protocol(w: &World, content: &RequestContent) {
    let approvals = w.store.lock_store().host_approvals();
    let location = w.location("any.yaml");
    let dynamics = || Arc::new(SystemDynamics);
    let clean = resolve_for(&w.store, &w.vars, dynamics(), &location, content).await;
    assert!(clean.is_ok(), "the user's own address");

    approvals
        .require(&RequestContent::default(), content)
        .unwrap();

    let refused = resolve_for(&w.store, &w.vars, dynamics(), &location, content).await;
    w.approve(&refused.unwrap_err());
    let offline = resolve_offline(&w.store, &w.vars, dynamics(), &location, content).await;
    assert!(offline.is_ok());
    let approved = resolve_for(&w.store, &w.vars, dynamics(), &location, content).await;
    assert!(approved.is_ok());
}
