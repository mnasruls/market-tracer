import { useState, type FormEvent } from "react";
import { useCreateAlert } from "../../api/alerts";
import type { AlertCondition, Instrument } from "../../api/types";
import { describe, parseTarget } from "./alertText";

const CONDITIONS: { value: AlertCondition; label: string }[] = [
  { value: "above", label: "Rises to" },
  { value: "below", label: "Falls to" },
  { value: "move", label: "Moves by %" },
];

const FIELD = "min-h-10 rounded-lg border border-line bg-bg px-3";

export function AlertForm({ instrument }: { instrument: Instrument }) {
  const [condition, setCondition] = useState<AlertCondition>("above");
  const [text, setText] = useState("");
  const [note, setNote] = useState("");
  const create = useCreateAlert();
  const target = parseTarget(text, condition, instrument.currency);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!target) return;
    create.mutate(
      { symbol: instrument.symbol, condition, target, note },
      {
        onSuccess: () => {
          setText("");
          setNote("");
        },
      },
    );
  };

  return (
    <form
      onSubmit={submit}
      className="rounded-xl border border-line bg-surface p-4 sm:p-5"
    >
      <div className="flex flex-wrap items-end gap-3">
        <label className="grid gap-1 text-sm">
          When the price
          <select
            value={condition}
            onChange={(event) => setCondition(event.target.value as AlertCondition)}
            className={FIELD}
          >
            {CONDITIONS.map(({ value, label }) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <label className="grid gap-1 text-sm">
          {condition === "move" ? "Percent" : `Price (${instrument.currency})`}
          <input
            value={text}
            onChange={(event) => setText(event.target.value)}
            inputMode="decimal"
            autoComplete="off"
            aria-describedby="alert-preview"
            className={`${FIELD} figures w-36`}
          />
        </label>
        <label className="grid min-w-48 grow gap-1 text-sm">
          Note (optional)
          <input
            value={note}
            onChange={(event) => setNote(event.target.value)}
            maxLength={200}
            autoComplete="off"
            className={FIELD}
          />
        </label>
        <button
          type="submit"
          disabled={!target || create.isPending}
          className="min-h-10 rounded-lg bg-gold px-4 font-medium text-bg disabled:cursor-not-allowed disabled:opacity-50"
        >
          Create alert
        </button>
      </div>
      <p id="alert-preview" aria-live="polite" className="mt-3 text-sm text-muted">
        {target
          ? `You get one message when ${instrument.name} ${describe(condition, target, instrument)}.`
          : text
            ? "Enter a number above zero, such as 2,900 or 2.5."
            : "Prices from Yahoo Finance arrive late, so those alerts do too."}
      </p>
      {create.isError && (
        <p role="alert" className="mt-2 text-sm">
          Could not create the alert: {create.error.message}.
        </p>
      )}
      {create.isSuccess && (
        <p role="status" className="mt-2 text-sm">
          {create.data.disarmed_at
            ? "Alert created. The price is already there, so it fires the next time it gets there."
            : "Alert created."}
        </p>
      )}
    </form>
  );
}
