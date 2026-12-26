import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Group, Hub, Member, OpenInvitation } from "../../store/hubs";
import { button, field } from "../sr6/ui";
import { t, tn } from "../../lang";
import { Ask, box, day, line, Status, useRun } from "./parts";

type Asked = { what: "remove"; member: Member } | { what: "lock"; member: Member; key: string };

/** For the game master: who belongs to the group, and invitations. */
export default function Members({ hub, onChanged }: { hub: Hub; onChanged: () => void }) {
  const [group, setGroup] = useState<Group | null>(null);
  const [open, setOpen] = useState<OpenInvitation[]>([]);
  /** The line to send, and for whom it is. "": somebody new. */
  const [made, setMade] = useState<{ id: string; text: string; name: string } | null>(null);
  const [asked, setAsked] = useState<Asked | null>(null);
  const { doing, trouble, run } = useRun();
  const read = async () => {
    setGroup(await invoke<Group>("hub_members", { hub: hub.id }));
    setOpen(await invoke<OpenInvitation[]>("hub_invitations", { hub: hub.id }));
  };
  useEffect(() => {
    void run(t("Asking the hub…"), read);
  }, [hub.id]);

  const invite = (member: Member | null) =>
    run(t("Making an invitation…"), async () => {
      const { invitation, open } = await invoke<{ invitation: string; open: OpenInvitation }>("hub_invite", { hub: hub.id, member: member?.id ?? null });
      setMade({ id: open.id, text: invitation, name: member?.name ?? "" });
      await read();
    });
  const takeBack = (id: string) =>
    run(t("Taking the invitation back…"), async () => {
      await invoke("hub_take_back_invitation", { hub: hub.id, id });
      if (made?.id === id) setMade(null);
      await read();
    });
  const nameOf = (id: string) => group?.members.find((m) => m.id === id)?.name ?? t("somebody who isn't here any more");
  const close = () => setAsked(null);

  return (
    <section className={box}>
      <h2 className="text-sm font-mono text-cyber-text-dim">// {t("The group")}</h2>
      <Status doing={doing} trouble={trouble} />
      {group && <button className={button} disabled={!!doing} onClick={() => invite(null)}>{t("Invite somebody new")}</button>}
      {made && <Made key={made.id} {...made} onClose={() => setMade(null)} />}
      {group?.members.map((member) => (
        <div key={member.id} className={line}>
          <p className="break-words">
            <span className="font-medium text-cyber-text">{member.name}</span>
            <span className="text-xs text-cyber-text-dim">
              {member.game_master && ` · ${t("Game master")}`}
              {` · ${tn(member.characters, "{n} character there", "{n} characters there")}`}
            </span>
          </p>
          <ul className="space-y-1">
            {member.keys.map((key) => (
              <li key={key.id} className="flex flex-wrap items-center gap-2 text-xs text-cyber-text-dim">
                <span className="flex-1 basis-60 min-w-0">{t("Computer that joined on {joined}, last here on {used}", { joined: day(key.created), used: day(key.used) })}</span>
                {key.id === group.this_computer ? (
                  <span>{t("This computer")}</span>
                ) : (
                  <button className={button} disabled={!!doing} aria-label={t("Lock out a computer of {name}", { name: member.name })} onClick={() => setAsked({ what: "lock", member, key: key.id })}>{t("Lock out…")}</button>
                )}
              </li>
            ))}
            {member.keys.length === 0 && <li className="text-xs text-cyber-yellow">{t("No computer can get in. Invite this member again.")}</li>}
          </ul>
          <div className="flex flex-wrap gap-2">
            <button className={button} disabled={!!doing} aria-label={t("Invite {name} again", { name: member.name })} onClick={() => invite(member)}>{t("Invite again")}</button>
            {member.id !== hub.me.id && (
              <button className={button} disabled={!!doing} aria-label={t("Remove {name}", { name: member.name })} onClick={() => setAsked({ what: "remove", member })}>{t("Remove…")}</button>
            )}
          </div>
        </div>
      ))}
      {group && <p className="text-xs text-cyber-text-dim">{t("Invite somebody again who has lost the key or uses a second computer. It is then the same member, with the same characters.")}</p>}

      {open.length > 0 && <h3 className="text-sm font-semibold text-cyber-heading">{t("Invitations nobody has used yet")}</h3>}
      {open.map((one) => (
        <div key={one.id} className={line}>
          <div className="flex flex-wrap items-center gap-2">
            <span className="flex-1 basis-60 min-w-0 break-words">
              {one.member === null
                ? t("For somebody new, until {date}", { date: day(one.expires) })
                : t("For {name}, until {date}", { name: nameOf(one.member), date: day(one.expires) })}
            </span>
            <button className={button} disabled={!!doing} onClick={() => takeBack(one.id)}>{t("Take back")}</button>
          </div>
        </div>
      ))}

      {asked?.what === "remove" && (
        <Ask
          title={t("Remove {name} from the group?", { name: asked.member.name })}
          yes={t("Remove for good")}
          doing={t("Removing the member…")}
          loses
          onYes={async () => {
            await invoke("hub_remove_member", { hub: hub.id, member: asked.member.id });
            await read();
            onChanged();
          }}
          onClose={close}
        >
          {asked.member.characters > 0 && <p>{tn(asked.member.characters, "This also deletes {n} character that the member has on the hub. There is no way back.", "This also deletes {n} characters that the member has on the hub. There is no way back.")}</p>}
          <p>{t("The characters in the member's own app aren't touched.")}</p>
        </Ask>
      )}
      {asked?.what === "lock" && (
        <Ask
          title={t("Lock out this computer of {name}?", { name: asked.member.name })}
          yes={t("Lock out")}
          doing={t("Locking it out…")}
          loses
          onYes={async () => {
            await invoke("hub_revoke_key", { hub: hub.id, key: asked.key });
            await read();
          }}
          onClose={close}
        >
          <p>{t("It can't read or change anything on the hub any more. The member's characters stay there. With a new invitation the computer can get in again.")}</p>
        </Ask>
      )}
    </section>
  );
}

/** An invitation to be copied. */
function Made({ text, name, onClose }: { text: string; name: string; onClose: () => void }) {
  const [copied, setCopied] = useState<boolean | null>(null);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
    } catch {
      // The window may not be allowed to. The player is told what to do instead.
      setCopied(false);
    }
  };
  return (
    <div className="border border-cyber-green/60 rounded p-3 space-y-2 text-sm">
      <p className="break-words">{name ? t("The invitation for {name}:", { name }) : t("The invitation for somebody new:")}</p>
      <textarea
        readOnly
        rows={4}
        aria-label={t("Invitation")}
        value={text}
        onFocus={(e) => e.target.select()}
        className={`${field} w-full font-mono text-xs break-all resize-none`}
      />
      <p>{t("It is for one person, and works once and for 7 days. Send it to them alone, and not where others can read it. It isn't shown again.")}</p>
      <div className="flex flex-wrap items-center gap-2">
        <button className={button} onClick={copy}>{t("Copy it")}</button>
        <button className={button} onClick={onClose}>{t("Done")}</button>
        {copied !== null && (
          <span role="status" className={`text-xs ${copied ? "text-cyber-green" : "text-cyber-yellow"}`}>
            {copied ? t("Copied.") : t("That didn't work. Click the text and copy it with Ctrl+C.")}
          </span>
        )}
      </div>
    </div>
  );
}
