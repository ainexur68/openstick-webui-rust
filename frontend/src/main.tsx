import { createRoot } from "react-dom/client";
import App from "./App";
import "./i18n";
import "./styles.css";
import "./theme";

createRoot(document.getElementById("root")!).render(<App />);
