import type { DraftComplexForm, FormDice, FormOption } from "../../store/types";
import { useMagicOwner } from "../magic/owner";
import { Button, canPay, FIELD, forKarma, Problem, Remove, Stepper, Text, useAnswer } from "../magic/parts";
import { optionLabel } from "./text";

/** The options built into an SR4 complex form. */
export default function FormOptions({ form, dice }: { form: DraftComplexForm; dice: FormDice }) {
  const { karma, busy, setForm, removeForm } = useMagicOwner();
  const known = useAnswer<FormOption[]>("list_form_options", { category: form.category });
  const mine = form.options ?? [];
  const price = dice.option_karma ?? 0;
  const change = (options: FormOption[]) => setForm({ ...form, options }, price);
  const raise = (name: string, rating: number) => change(mine.map((o) => (o.name === name ? { ...o, rating } : o)));
  const left = (known.answer ?? []).filter((o) => !mine.some((m) => m.name === o.name));
  const pays = canPay(karma, price);
  if (mine.length === 0 && left.length === 0) return <Problem text={known.error} />;
  return (
    <div className="w-full flex flex-wrap items-center gap-3 pl-4">
      <Problem text={known.error} />
      {mine.map((o) => (
        <span key={o.name} className="flex items-center gap-2">
          <Text>{removeForm ? o.name : optionLabel(o)}</Text>
          {removeForm && o.most > 0 && (
            <Stepper name={o.name} value={o.rating} min={1} max={o.most} disabled={busy} onChange={(n) => raise(o.name, n)} />
          )}
          {!removeForm && o.rating < o.most && (
            <Button label={`Raise ${o.name}`} disabled={busy || !pays} onClick={() => raise(o.name, o.rating + 1)}>
              To {o.rating + 1}{forKarma(karma, price)}
            </Button>
          )}
          {removeForm && <Remove name={o.name} disabled={busy} onClick={() => change(mine.filter((m) => m.name !== o.name))} />}
        </span>
      ))}
      {mine.length < (dice.option_room ?? 0) && left.length > 0 && (
        <select
          aria-label={`Option for ${form.name}`}
          value=""
          disabled={busy || !pays}
          onChange={(e) => {
            const chosen = left.find((o) => o.name === e.target.value);
            if (chosen) change([...mine, chosen]);
          }}
          className={FIELD}
        >
          <option value="">Add an option{forKarma(karma, price)}…</option>
          {left.map((o) => <option key={o.name}>{o.name}</option>)}
        </select>
      )}
    </div>
  );
}
