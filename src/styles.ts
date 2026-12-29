// Every stylesheet, in cascade order. Screens load on demand, so without this list their
// styles would arrive after the shared ones and win ties they used to lose.
import "./features/environments/environments.css";
import "./features/git/git.css";
import "./features/collections/collections.css";
import "./features/removals/removals.css";
import "./features/response/viewer.css";
import "./features/journeys/journeys.css";
import "./features/mocks/mocks.css";
import "./features/webhooks/webhooks.css";
import "@xyflow/react/dist/style.css";
import "./features/startFailure.css";
import "./features/ws/ws.css";
import "./features/soap/soap.css";
import "./features/response/response.css";
import "./features/request/request.css";
import "./features/grpc/grpc.css";
import "@fontsource-variable/atkinson-hyperlegible-next";
import "@fontsource-variable/atkinson-hyperlegible-mono";
import "./theme/tokens.css";
import "./theme/base.css";
import "./ui/ui.css";
import "./shell/shell.css";
import "./theme/motion.css";
