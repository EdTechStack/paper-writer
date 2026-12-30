import "../../../ui/src/design/tokens.css";
import "../../../ui/src/design/typography.css";
import "../../../ui/src/design/base.css";
import "./panel.css";
import { createSession } from "../session";
import { mountPanel } from "./panel";

const host = document.getElementById("root");
if (!host) throw new Error("Missing #root");

const session = createSession();
mountPanel(host, session);
