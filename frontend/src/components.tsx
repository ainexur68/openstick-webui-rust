import {
  createContext,
  useContext,
  useState,
  type ReactNode,
  type FormEvent,
} from "react";
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  ChevronRight,
  LoaderCircle,
  RefreshCw,
  X,
} from "lucide-react";
import { OperationScope, PageOperations, useJobs } from "./jobs";
import { useI18n } from "./i18n";

type Actions = {
  act: (
    action: string,
    params?: Record<string, string>,
    warning?: string,
    scope?: string,
    onDone?: () => void,
  ) => Promise<void>;
  confirm: (
    title: string,
    detail: string,
    callback: () => Promise<void>,
  ) => void;
  notify: (text: string, error?: boolean) => void;
  openJobs: () => void;
};
const ActionContext = createContext<Actions>(null!);
export const useActions = () => {
  const actions = useContext(ActionContext);
  const scope = useContext(OperationScope);
  return {
    ...actions,
    act: (
      action: string,
      params?: Record<string, string>,
      warning?: string,
      onDone?: () => void,
    ) => actions.act(action, params, warning, scope, onDone),
  };
};

export function ActionProvider({
  children,
  onOpenJobs,
}: {
  children: ReactNode;
  onOpenJobs: () => void;
}) {
  const { run } = useJobs();
  const { lang, t } = useI18n();
  const [dialog, setDialog] = useState<{
    title: string;
    detail: string;
    callback: () => Promise<void>;
  } | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<{ text: string; error: boolean } | null>(
    null,
  );
  function notify(text: string, error = false) {
    setNotice({ text, error });
  }
  function confirm(
    title: string,
    detail: string,
    callback: () => Promise<void>,
  ) {
    setDialog({ title, detail, callback });
  }
  async function perform(
    action: string,
    params: Record<string, string>,
    scope: string,
    onDone?: () => void,
  ) {
    const result = await run(action, params, scope);
    if (!result.job) {
      notify(result.message ? t(result.message) : t("Configuration saved"));
    }
    onDone?.();
  }
  async function act(
    action: string,
    params: Record<string, string> = {},
    warning = "",
    scope = "overview",
    onDone?: () => void,
  ) {
    if (["diagnostic", "wifi.scan"].includes(action)) {
      try {
        await perform(action, params, scope, onDone);
      } catch (error) {
        notify((error as Error).message, true);
      }
      return;
    }
    const defaultTitle = action.replaceAll(".", " › ");
    const title =
      lang === "zh-CN" && t(action) !== action ? t(action) : defaultTitle;
    confirm(title, warning || t("Apply this change to the device?"), () =>
      perform(action, params, scope, onDone),
    );
  }
  return (
    <ActionContext.Provider
      value={{ act, confirm, notify, openJobs: onOpenJobs }}
    >
      {children}
      {notice && (
        <div className={`toast ${notice.error ? "error" : ""}`} role="status">
          {notice.error ? (
            <AlertTriangle size={18} />
          ) : (
            <CheckCircle2 size={18} />
          )}
          <span>{notice.text}</span>
          <button
            className="icon-button"
            aria-label={t("Dismiss notification")}
            onClick={() => setNotice(null)}
          >
            <X size={16} />
          </button>
        </div>
      )}
      {dialog && (
        <Modal
          title={t("Confirm device change")}
          onClose={() => !busy && setDialog(null)}
        >
          <div className="confirm-icon">
            <AlertTriangle size={25} />
          </div>
          <h3>{dialog.title}</h3>
          <p className="muted preserve">{dialog.detail}</p>
          <div className="form-actions">
            <button disabled={busy} onClick={() => setDialog(null)}>
              {t("Cancel")}
            </button>
            <button
              className="primary"
              disabled={busy}
              onClick={async () => {
                setBusy(true);
                try {
                  await dialog.callback();
                  setDialog(null);
                } catch (error) {
                  notify((error as Error).message, true);
                } finally {
                  setBusy(false);
                }
              }}
            >
              {busy ? (
                <LoaderCircle className="spin" size={16} />
              ) : (
                <Check size={16} />
              )}{" "}
              {t("Confirm change")}
            </button>
          </div>
        </Modal>
      )}
    </ActionContext.Provider>
  );
}

export function Card({
  title,
  subtitle,
  children,
  actions,
  className = "",
}: {
  title?: string;
  subtitle?: string;
  children: ReactNode;
  actions?: ReactNode;
  className?: string;
}) {
  return (
    <section className={`card ${className}`}>
      {title && (
        <div className="card-heading">
          <div>
            <h2>{title}</h2>
            {subtitle && <p>{subtitle}</p>}
          </div>
          {actions}
        </div>
      )}
      <div className="card-body">{children}</div>
    </section>
  );
}
export type LedTone = "ok" | "warn" | "danger" | "off";
// The signature status light. One component for every place a state is shown.
export function Led({ tone = "off", on }: { tone?: LedTone; on?: boolean }) {
  return (
    <span
      className={`led ${tone} ${(on ?? tone !== "off") ? "on" : ""}`}
      aria-hidden="true"
    />
  );
}
const badgeTones: Record<string, LedTone> = {
  green: "ok",
  amber: "warn",
  red: "danger",
};
export function Badge({
  children,
  tone = "neutral",
}: {
  children: ReactNode;
  tone?: string;
}) {
  return (
    <span className={`badge ${badgeTones[tone] || ""}`}>
      <Led tone={badgeTones[tone] || "off"} />
      {children}
    </span>
  );
}
export function Notice({
  children,
  danger = false,
}: {
  children: ReactNode;
  danger?: boolean;
}) {
  return (
    <div className={`notice ${danger ? "danger" : ""}`}>
      <AlertTriangle size={17} />
      <div>{children}</div>
    </div>
  );
}
export function ErrorBox({ error }: { error?: string }) {
  return error ? <Notice danger>{error}</Notice> : null;
}
export function Loading() {
  const { t } = useI18n();
  return (
    <div className="loading">
      <LoaderCircle size={20} className="spin" /> {t("Reading device…")}
    </div>
  );
}
export function Empty({ children }: { children: ReactNode }) {
  return <div className="empty">{children}</div>;
}
export function Refresh({ onClick }: { onClick: () => void }) {
  const { t } = useI18n();
  return (
    <button onClick={onClick}>
      <RefreshCw size={14} />
      {t("Refresh")}
    </button>
  );
}
export function Field({
  label,
  hint,
  children,
}: {
  label: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <label className="field">
      <span>{label}</span>
      {children}
      {hint && <small>{hint}</small>}
    </label>
  );
}
export function Input({
  label,
  hint,
  ...props
}: React.InputHTMLAttributes<HTMLInputElement> & {
  label: string;
  hint?: string;
}) {
  return (
    <Field label={label} hint={hint}>
      <input aria-label={label} {...props} />
    </Field>
  );
}
export function Select({
  label,
  options,
  hint,
  ...props
}: React.SelectHTMLAttributes<HTMLSelectElement> & {
  label: string;
  options: (string | [string, string])[];
  hint?: string;
}) {
  return (
    <Field label={label} hint={hint}>
      <select aria-label={label} {...props}>
        {options.map((option) => {
          const [value, text] =
            typeof option === "string" ? [option, option] : option;
          return (
            <option key={value} value={value}>
              {text}
            </option>
          );
        })}
      </select>
    </Field>
  );
}
export function KV({ rows }: { rows: [string, ReactNode][] }) {
  const { t } = useI18n();
  return (
    <dl className="kv">
      {rows.map(([key, value]) => (
        <div key={key}>
          <dt>{key}</dt>
          <dd>{value || <span className="muted">{t("Not reported")}</span>}</dd>
        </div>
      ))}
    </dl>
  );
}
export function Tabs({
  value,
  onChange,
  items,
}: {
  value: string;
  onChange: (value: string) => void;
  items: string[];
}) {
  const { t } = useI18n();
  return (
    <div className="tabs">
      {items.map((item) => (
        <button
          className={value === item ? "active" : ""}
          key={item}
          onClick={() => onChange(item)}
        >
          {t(item)}
        </button>
      ))}
    </div>
  );
}
export function Modal({
  title,
  children,
  onClose,
  wide = false,
}: {
  title: string;
  children: ReactNode;
  onClose: () => void;
  wide?: boolean;
}) {
  const { t } = useI18n();
  return (
    <div
      className="modal-backdrop"
      onClick={(event) => event.target === event.currentTarget && onClose()}
    >
      <section
        className={`modal ${wide ? "wide" : ""}`}
        role="dialog"
        aria-modal="true"
        aria-label={title}
      >
        <div className="modal-heading">
          <h2>{title}</h2>
          <button
            className="icon-button"
            aria-label={t("Close dialog")}
            onClick={onClose}
          >
            <X size={20} />
          </button>
        </div>
        {children}
      </section>
    </div>
  );
}
export function Form({
  children,
  onSubmit,
  submit,
}: {
  children: ReactNode;
  onSubmit: (event: FormEvent<HTMLFormElement>) => void;
  submit?: string;
}) {
  const { t } = useI18n();
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        onSubmit(event);
      }}
    >
      {children}
      <div className="form-actions">
        <button className="primary" type="submit">
          {submit ?? t("Save changes")}
        </button>
      </div>
    </form>
  );
}
export function Code({ children }: { children: ReactNode }) {
  const { t } = useI18n();
  return <pre className="code">{children || t("No output.")}</pre>;
}
export function PageIntro({
  eyebrow,
  title,
  description,
  children,
}: {
  eyebrow?: string;
  title: string;
  description: string;
  children?: ReactNode;
}) {
  return (
    <>
      <div className="page-intro">
        <div>
          {eyebrow && <div className="eyebrow">{eyebrow}</div>}
          <h1>{title}</h1>
          <p>{description}</p>
        </div>
        <div className="toolbar">{children}</div>
      </div>
      <PageOperations />
    </>
  );
}
export function LinkButton({
  children,
  onClick,
}: {
  children: ReactNode;
  onClick: () => void;
}) {
  return (
    <button className="text-button" onClick={onClick}>
      {children}
      <ChevronRight size={15} />
    </button>
  );
}
