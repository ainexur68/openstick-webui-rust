import { useEffect, useRef, useState } from "react";
import { Terminal as XTerm } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import "@xterm/xterm/css/xterm.css";
import { terminalURL } from "../api";
import { t as translate, useI18n } from "../i18n";
import { Badge, Card, PageIntro } from "../components";

export default function Terminal({ username }: { username: string }) {
  const { t } = useI18n();
  const container = useRef<HTMLDivElement>(null),
    [revision, setRevision] = useState(0),
    [connected, setConnected] = useState(false);
  useEffect(() => {
    setConnected(false);
    const terminal = new XTerm({
      cursorBlink: true,
      fontSize: 13,
      fontFamily: '"SFMono-Regular", Consolas, monospace',
      scrollback: 5000,
      theme: {
        background: "#0c0c0e",
        foreground: "#e4e4e7",
        cursor: "#6ea8fe",
        green: "#86e0a8",
        blue: "#8db8ff",
        magenta: "#b9a5ff",
      },
    });
    const fit = new FitAddon();
    terminal.loadAddon(fit);
    terminal.open(container.current!);
    fit.fit();
    const socket = new WebSocket(terminalURL());
    socket.binaryType = "arraybuffer";
    const resize = () => {
      fit.fit();
      if (socket.readyState === WebSocket.OPEN)
        socket.send(
          JSON.stringify({
            type: "resize",
            cols: terminal.cols,
            rows: terminal.rows,
          }),
        );
    };
    socket.onopen = () => {
      setConnected(true);
      resize();
      terminal.focus();
    };
    socket.onmessage = (event) =>
      terminal.write(
        typeof event.data === "string"
          ? event.data
          : new Uint8Array(event.data),
      );
    socket.onclose = () => {
      setConnected(false);
      terminal.writeln(
        translate(
          "\r\n\x1b[33mSession closed. Click Reconnect to start a new shell.\x1b[0m",
        ),
      );
    };
    socket.onerror = () =>
      terminal.writeln(
        translate("\r\nUnable to connect. Check that you are signed in."),
      );
    const input = terminal.onData((data) => {
      if (socket.readyState === WebSocket.OPEN)
        socket.send(JSON.stringify({ type: "input", data }));
    });
    const observer = new ResizeObserver(resize);
    observer.observe(container.current!);
    const heartbeat = setInterval(() => {
      if (socket.readyState === WebSocket.OPEN)
        socket.send(JSON.stringify({ type: "heartbeat" }));
    }, 30000);
    return () => {
      clearInterval(heartbeat);
      observer.disconnect();
      input.dispose();
      socket.onclose = null;
      socket.close();
      terminal.dispose();
    };
  }, [revision]);
  return (
    <>
      <PageIntro
        title={t("Web terminal")}
        description={t(
          "A shell on the stick as your signed-in Debian account.",
        )}
      >
        <Badge tone={connected ? "green" : "red"}>
          {connected
            ? t("Connected · {user}", { user: username })
            : t("Disconnected")}
        </Badge>
        <button onClick={() => setRevision((value) => value + 1)}>
          {t("Reconnect")}
        </button>
      </PageIntro>
      <Card className="terminal-card">
        <div className="terminal-title">
          <span>{t("{user}@openstick · login shell", { user: username })}</span>
          <span className="terminal-meta">PTY / xterm-256color</span>
        </div>
        <div className="terminal-container">
          {/* xterm's fit addon measures this box, so it must have no padding. */}
          <div className="terminal-screen" ref={container} />
        </div>
      </Card>
    </>
  );
}
