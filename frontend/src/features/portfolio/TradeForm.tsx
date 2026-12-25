import { useQuery } from "@tanstack/react-query";
import { useState, type FormEvent, type ReactNode } from "react";
import { pastRateQuery, useAddTrade, type Side } from "../../api/portfolio";
import type { Instrument } from "../../api/types";
import { localDate } from "../../lib/date";
import { formatPrice } from "../../lib/format";
import { formatQuantity, unitPrice } from "./amounts";
import { currenciesOf, readTrade, unitsOf, type Unit } from "./tradeInput";

const FIELD = "min-h-10 w-full rounded-lg border border-line bg-bg px-3";

const UNIT_LABEL: Record<Unit, string> = {
  lot: "lots of 100",
  share: "shares",
  coin: "coins",
  gram: "grams",
};

export function TradeForm({ instruments }: { instruments: Instrument[] }) {
  const [symbol, setSymbol] = useState(instruments[0]?.symbol ?? "");
  const instrument = instruments.find((item) => item.symbol === symbol);
  return (
    <div className="rounded-xl border border-line bg-surface p-4 sm:p-5">
      <Labelled label="Asset" className="sm:max-w-xs">
        <select
          value={symbol}
          onChange={(event) => setSymbol(event.target.value)}
          className={FIELD}
        >
          {instruments.map((item) => (
            <option key={item.symbol} value={item.symbol}>
              {item.name} ({item.symbol})
            </option>
          ))}
        </select>
      </Labelled>
      {/* A new key clears fields that belong to another asset. */}
      {instrument && <Fields key={symbol} instrument={instrument} />}
    </div>
  );
}

function Fields({ instrument }: { instrument: Instrument }) {
  const units = unitsOf(instrument);
  const currencies = currenciesOf(instrument);
  const today = localDate(new Date());
  const [side, setSide] = useState<Side>("buy");
  const [quantity, setQuantity] = useState("");
  const [unit, setUnit] = useState<Unit>(units[0] ?? "share");
  const [price, setPrice] = useState("");
  const [currency, setCurrency] = useState(currencies[0] ?? "IDR");
  const [fee, setFee] = useState("");
  const [date, setDate] = useState(today);
  // Null until typed, so the looked-up rate can fill the field.
  const [typedRate, setTypedRate] = useState<string | null>(null);
  const foreign = instrument.currency !== "IDR";
  const past = useQuery({
    ...pastRateQuery(date),
    enabled: foreign && date !== "" && date <= today,
  });
  const rate = typedRate ?? past.data?.usd_idr ?? "";
  const add = useAddTrade();
  const result = readTrade(
    { side, quantity, unit, price, currency, fee, rate, date },
    instrument,
  );
  const trade = "trade" in result ? result.trade : null;
  const wrong = (field: string, typed: string) =>
    typed.trim() !== "" &&
    "invalid" in result &&
    (result.invalid as string[]).includes(field);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!trade) return;
    add.mutate(trade, {
      onSuccess: () => {
        setQuantity("");
        setPrice("");
        setFee("");
      },
    });
  };

  const per = units.at(-1) ?? "share";
  return (
    <form onSubmit={submit} className="mt-4">
      <fieldset className="flex w-fit rounded-lg border border-line p-1">
        <legend className="sr-only">Type</legend>
        {(["buy", "sell"] as const).map((option) => (
          <label
            key={option}
            className="grid min-h-9 cursor-pointer place-items-center rounded-md px-5 text-sm font-medium text-muted has-checked:bg-gold has-checked:text-bg has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-gold"
          >
            <input
              type="radio"
              name="side"
              className="sr-only"
              checked={side === option}
              onChange={() => setSide(option)}
            />
            {option === "buy" ? "Buy" : "Sell"}
          </label>
        ))}
      </fieldset>
      <div className="mt-4 grid grid-cols-1 gap-3 min-[420px]:grid-cols-2 lg:grid-cols-4">
        <Labelled label={units.length > 1 ? "Quantity" : `Quantity (${UNIT_LABEL[per]})`}>
          <NumberInput
            value={quantity}
            onChange={setQuantity}
            invalid={wrong("quantity", quantity)}
          />
        </Labelled>
        {units.length > 1 && (
          <Choice label="Unit" value={unit} onChange={(value) => setUnit(value as Unit)}>
            {units.map((option) => (
              <option key={option} value={option}>
                {UNIT_LABEL[option]}
              </option>
            ))}
          </Choice>
        )}
        <Labelled label={`Price per ${per}`}>
          <NumberInput
            value={price}
            onChange={setPrice}
            invalid={wrong("price", price)}
          />
        </Labelled>
        {currencies.length > 1 && (
          <Choice label="Paid in" value={currency} onChange={setCurrency}>
            {currencies.map((option) => (
              <option key={option}>{option}</option>
            ))}
          </Choice>
        )}
        <Labelled label={`Total fee (${currency}, optional)`}>
          <NumberInput value={fee} onChange={setFee} invalid={wrong("fee", fee)} />
        </Labelled>
        <Labelled label="Date">
          <input
            type="date"
            required
            value={date}
            min="2002-01-01"
            max={today}
            onChange={(event) => {
              setDate(event.target.value);
              setTypedRate(null);
            }}
            className={FIELD}
          />
        </Labelled>
        {foreign && (
          <Labelled label="Rupiah per dollar that day">
            <NumberInput
              value={rate}
              onChange={setTypedRate}
              invalid={wrong("rate", rate)}
              placeholder={past.isFetching ? "Looking up" : ""}
            />
          </Labelled>
        )}
      </div>
      <p aria-live="polite" className="mt-3 text-sm text-muted">
        {trade
          ? `${side === "buy" ? "Buy" : "Sell"} ${formatQuantity(trade.quantity, instrument)} of ${instrument.name} at ${unitPrice(trade.price, currency)} per ${per}${trade.fee === "0" ? "" : `, ${side === "buy" ? "plus" : "less"} a fee of ${unitPrice(trade.fee, currency)}`}${trade.usd_idr ? `, at ${formatPrice(trade.usd_idr, "IDR", 0)} per dollar` : ""}.`
          : hint(past.isError && rate === "", currency)}
      </p>
      <button
        type="submit"
        disabled={!trade || add.isPending}
        className="mt-3 min-h-10 rounded-lg bg-gold px-4 font-medium text-bg disabled:cursor-not-allowed disabled:opacity-50"
      >
        Save transaction
      </button>
      {add.isError && (
        <p role="alert" className="mt-2 text-sm">
          Could not save: {add.error.message}.
        </p>
      )}
      {add.isSuccess && (
        <p role="status" className="mt-2 text-sm">
          Transaction saved.
        </p>
      )}
    </form>
  );
}

function hint(rateFailed: boolean, currency: string): string {
  if (rateFailed) return "The exchange rate could not be looked up. Please type it in.";
  const example = currency === "IDR" ? "2,900 or 2.900" : "1,250.50";
  return `Enter amounts like ${example}. For shares bought before a stock split, use today's share count and price.`;
}

function Labelled(props: { label: string; className?: string; children: ReactNode }) {
  return (
    <label className={`grid min-w-0 gap-1 text-sm ${props.className ?? ""}`}>
      {props.label}
      {props.children}
    </label>
  );
}

function Choice(props: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  children: ReactNode;
}) {
  return (
    <Labelled label={props.label}>
      <select
        value={props.value}
        onChange={(event) => props.onChange(event.target.value)}
        className={FIELD}
      >
        {props.children}
      </select>
    </Labelled>
  );
}

function NumberInput(props: {
  value: string;
  onChange: (value: string) => void;
  invalid: boolean;
  placeholder?: string;
}) {
  return (
    <input
      value={props.value}
      onChange={(event) => props.onChange(event.target.value)}
      inputMode="decimal"
      autoComplete="off"
      placeholder={props.placeholder}
      aria-invalid={props.invalid}
      className={`${FIELD} figures aria-invalid:border-down`}
    />
  );
}
