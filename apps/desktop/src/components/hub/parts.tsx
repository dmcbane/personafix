import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { fmtErr } from "../../utils";
import { button } from "../sr6/ui";
import { language, t } from "../../lang";

export const box = "bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3";
export const line = "border border-cyber-border rounded bg-cyber-surface px-3 py-2 space-y-2 text-sm";
const danger = "px-3 py-1 text-xs font-mono border border-cyber-red/60 hover:border-cyber-red text-cyber-red rounded transition-colors disabled:opacity-30";

/** A day, from seconds since 1970. */
export function day(seconds: number) {
  const code = language() === "x-marked" ? "en" : language();
  return new Date(seconds * 1000).toLocaleDateString(code, { dateStyle: "medium" });
}

export interface Trouble {
  /** Such as "hub_away", see docs/hub.md. */
  kind: string;
  text: string;
}

const troubleOf = (err: unknown): Trouble => ({
  kind: err && typeof err === "object" && "kind" in err ? String(err.kind) : "",
  text: fmtErr(err),
});

/** Runs one thing at a time, and keeps what it is and what went wrong. */
export function useRun() {
  const [doing, setDoing] = useState("");
  const [trouble, setTrouble] = useState<Trouble | null>(null);
  // Only the latest one says anything.
  const latest = useRef(0);
  /** Whether it worked. */
  const run = useCallback(async (what: string, work: () => Promise<void>) => {
    const own = ++latest.current;
    setDoing(what);
    setTrouble(null);
    try {
      await work();
      return true;
    } catch (err) {
      if (own === latest.current) setTrouble(troubleOf(err));
      return false;
    } finally {
      if (own === latest.current) setDoing("");
    }
  }, []);
  return { doing, trouble, run };
}

/** What is going on, or what went wrong. */
export function Status({ doing, trouble }: { doing: string; trouble?: Trouble | null }) {
  if (doing) {
    return (
      <p role="status" className="text-sm text-cyber-text-dim flex items-center gap-2">
        <span aria-hidden className="inline-block w-3 h-3 rounded-full border-2 border-cyber-green border-t-transparent animate-spin" />
        {doing}
      </p>
    );
  }
  return trouble ? <p role="alert" className="text-sm text-cyber-red break-words">{trouble.text}</p> : null;
}

/** A question in a window of its own. What it does stays in it until it is done. */
export function Ask(props: {
  title: string;
  children: ReactNode;
  /** What the player says yes to. */
  yes: string;
  doing: string;
  /** Something is lost by it. */
  loses?: boolean;
  /** false: the question isn't complete yet. */
  ready?: boolean;
  /** `onYes` closes it, or shows something else. */
  stays?: boolean;
  onYes: () => Promise<void>;
  onClose: () => void;
}) {
  const { doing, trouble, run } = useRun();
  return (
    <Dialog title={props.title} onClose={doing ? undefined : props.onClose}>
      {props.children}
      <Status doing={doing} trouble={trouble} />
      <div className="flex flex-wrap justify-end gap-2">
        <button autoFocus className={button} disabled={!!doing} onClick={props.onClose}>{t("Cancel")}</button>
        <button
          className={props.loses ? danger : button}
          disabled={!!doing || props.ready === false}
          onClick={async () => {
            if ((await run(props.doing, props.onYes)) && !props.stays) props.onClose();
          }}
        >
          {props.yes}
        </button>
      </div>
    </Dialog>
  );
}

/** `onClose`: undefined while it has to stay open. */
export function Dialog({ title, onClose, children }: { title: string; onClose?: () => void; children: ReactNode }) {
  const own = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const dialog = own.current;
    dialog?.showModal();
    return () => dialog?.close();
  }, []);
  return (
    <dialog
      ref={own}
      role="alertdialog"
      aria-label={title}
      onCancel={(e) => {
        e.preventDefault();
        onClose?.();
      }}
      className="!m-auto w-full max-w-lg bg-cyber-card border border-cyber-border rounded-lg p-5 space-y-4 text-sm text-cyber-text backdrop:bg-cyber-bg/80"
    >
      <h2 className="text-base font-semibold text-cyber-heading break-words">{title}</h2>
      {children}
    </dialog>
  );
}
