import { useState } from "react";
import { MessageSquare, Send, Trash2 } from "lucide-react";
import { Badge, Card, Empty, Field, Form, Input } from "../../components";

type Message = {
  id: string;
  number: string;
  text: string;
  state: string;
  timestamp: string;
  direction: "in" | "out";
};

const stateBadge: Record<string, [string, string]> = {
  receiving: ["amber", "Incomplete"],
  unknown: ["neutral", "Draft"],
  stored: ["neutral", "Draft"],
  sending: ["amber", "Sending"],
  sent: ["green", "Sent"],
};

function when(timestamp: string) {
  if (!timestamp) return "";
  const date = new Date(timestamp);
  if (Number.isNaN(date.getTime())) return timestamp;
  const today = new Date().toDateString() === date.toDateString();
  return today
    ? date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })
    : date.toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
}

// GSM 7-bit fits 160 characters per part; anything else is UCS-2 at 70.
function segments(text: string) {
  const gsm = /^[\x20-\x7E\n\r£¥èéùìòÇØøÅåΔ_ΦΓΛΩΠΨΣΘΞÆæßÉ¡ÄÖÑÜ§¿äöñüà]*$/.test(text);
  const single = gsm ? 160 : 70;
  const multi = gsm ? 153 : 67;
  const parts = text.length <= single ? 1 : Math.ceil(text.length / multi);
  return { parts, limit: parts === 1 ? single : parts * multi };
}

export default function SmsTab({
  messages,
  modemAct,
}: {
  messages: Message[];
  modemAct: (
    action: string,
    params?: Record<string, string>,
    warning?: string,
    onDone?: () => void,
  ) => void;
}) {
  const [draft, setDraft] = useState({ number: "", text: "" });
  const count = segments(draft.text);
  return (
    <div className="grid two-one">
      <Card
        title="Inbox"
        subtitle={messages.length ? `${messages.length} on the SIM and modem` : "Messages stored on the SIM and modem"}
        actions={<MessageSquare size={18} className="muted" />}
      >
        {messages.length ? (
          <div className="sms-list">
            {messages.map((m) => {
              const badge = stateBadge[m.state];
              return (
                <article className={`sms ${m.direction}`} key={m.id}>
                  <header>
                    <strong>{m.direction === "out" ? `To ${m.number}` : m.number || "Unknown sender"}</strong>
                    {badge && <Badge tone={badge[0]}>{badge[1]}</Badge>}
                    <time className="muted">{when(m.timestamp)}</time>
                  </header>
                  <p>{m.text || <span className="muted">No text content</span>}</p>
                  <footer className="inline-actions">
                    {m.direction === "out" && m.state !== "sent" && (
                      <button
                        onClick={() =>
                          modemAct("sms.send", { sms: m.id }, `Send this message to ${m.number}? Carrier charges may apply.`)
                        }
                      >
                        <Send size={13} />
                        Send
                      </button>
                    )}
                    {m.direction === "in" && /^\+?\d{3,}$/.test(m.number) && (
                      <button onClick={() => setDraft((old) => ({ ...old, number: m.number }))}>Reply</button>
                    )}
                    <button
                      className="icon-button danger-text"
                      aria-label="Delete message"
                      title="Delete message"
                      onClick={() => modemAct("sms.delete", { sms: m.id }, "Delete this message from the SIM? This cannot be undone.")}
                    >
                      <Trash2 size={15} />
                    </button>
                  </footer>
                </article>
              );
            })}
          </div>
        ) : (
          <Empty>No messages.</Empty>
        )}
      </Card>
      <Card title="New message">
        <Form
          submit="Send"
          onSubmit={() =>
            modemAct(
              "sms.create",
              { ...draft, send: "true" },
              `Send this message to ${draft.number}? Carrier charges may apply.`,
              () => setDraft({ number: "", text: "" }),
            )
          }
        >
          <Input
            label="To"
            type="tel"
            placeholder="+94771234567"
            required
            value={draft.number}
            onChange={(event) => setDraft((old) => ({ ...old, number: event.target.value }))}
          />
          <Field
            label="Message"
            hint={`${draft.text.length} / ${count.limit} characters, ${count.parts} ${count.parts === 1 ? "part" : "parts"}`}
          >
            <textarea
              required
              rows={6}
              maxLength={1600}
              value={draft.text}
              onChange={(event) => setDraft((old) => ({ ...old, text: event.target.value }))}
            />
          </Field>
        </Form>
      </Card>
    </div>
  );
}
