import { useState, type FormEvent } from "react";
import { useAddEvent, type NewEvent } from "../../api/events";
import type { Instrument } from "../../api/types";
import { localDate } from "../../lib/date";
import { parsePositive } from "../../lib/number";

const FIELD = "min-h-10 w-full rounded-lg border border-line bg-bg px-3";

/** For dates no free source lists in advance, such as IDX dividends. */
export function EventForm({ instrument }: { instrument: Instrument }) {
  const [kind, setKind] = useState<NewEvent["kind"]>("dividend");
  const [date, setDate] = useState("");
  const [typed, setTyped] = useState("");
  const add = useAddEvent();
  const dividend = kind === "dividend";
  // Rupiah dividends can have decimals, so only full groups count as thousands.
  const grouped =
    instrument.currency === "IDR" && /^\d{1,3}(\.\d{3})+$/.test(typed.trim());
  const amount = parsePositive(typed, grouped);
  const unclear = dividend && typed.trim() !== "" && amount === null;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (unclear) return;
    add.mutate(
      { kind, symbol: instrument.symbol, date, amount: dividend ? amount : null },
      {
        onSuccess: () => {
          setDate("");
          setTyped("");
        },
      },
    );
  };

  return (
    <details className="mt-4 rounded-xl border border-line">
      <summary className="cursor-pointer px-4 py-3 text-sm font-medium">
        Add a date
      </summary>
      <form onSubmit={submit} className="border-t border-line p-4">
        <div className="grid gap-3 sm:grid-cols-3">
          <label className="grid gap-1 text-sm">
            Type
            <select
              value={kind}
              onChange={(event) => setKind(event.target.value as NewEvent["kind"])}
              className={FIELD}
            >
              <option value="dividend">Dividend</option>
              <option value="earnings">Earnings report</option>
            </select>
          </label>
          <label className="grid gap-1 text-sm">
            {dividend ? "Ex-date" : "Date"}
            <input
              type="date"
              required
              min={localDate(new Date())}
              value={date}
              onChange={(event) => setDate(event.target.value)}
              className={FIELD}
            />
          </label>
          {dividend && (
            <label className="grid gap-1 text-sm">
              Amount a share ({instrument.currency}, optional)
              <input
                value={typed}
                onChange={(event) => setTyped(event.target.value)}
                inputMode="decimal"
                autoComplete="off"
                aria-invalid={unclear}
                className={`${FIELD} figures aria-invalid:border-down`}
              />
            </label>
          )}
        </div>
        {dividend && (
          <p className="mt-3 text-sm text-muted">
            The ex-date is the first trading day after the cum date.
          </p>
        )}
        <button
          type="submit"
          disabled={!date || unclear || add.isPending}
          className="mt-3 min-h-10 rounded-lg bg-gold px-4 font-medium text-bg disabled:cursor-not-allowed disabled:opacity-50"
        >
          Add date
        </button>
        {add.isError && (
          <p role="alert" className="mt-2 text-sm">
            Could not add it: {add.error.message}.
          </p>
        )}
        {add.isSuccess && (
          <p role="status" className="mt-2 text-sm">
            Date added.
          </p>
        )}
      </form>
    </details>
  );
}
