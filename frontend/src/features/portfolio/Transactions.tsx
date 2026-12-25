import { useRef, useState } from "react";
import {
  EXPORT_URL,
  useDeleteTrade,
  useImport,
  type Transaction,
} from "../../api/portfolio";
import type { Instrument } from "../../api/types";
import type { amounts } from "./amounts";

const BUTTON =
  "inline-grid min-h-9 cursor-pointer place-items-center rounded-lg border border-line px-3 text-sm font-medium hover:bg-raised disabled:opacity-50";
const PAGE = 20;

const day = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
  year: "numeric",
  timeZone: "UTC",
});

export function Transactions(props: {
  transactions: Transaction[];
  instruments: Instrument[];
  format: ReturnType<typeof amounts>;
}) {
  const [shown, setShown] = useState(PAGE);
  const { transactions, instruments, format } = props;
  return (
    <>
      {transactions.length > 0 && (
        <ul className="rounded-xl border border-line bg-surface px-4 sm:px-5">
          {transactions.slice(0, shown).map((item) => {
            const instrument = instruments.find((other) => other.symbol === item.symbol);
            return (
              instrument && (
                <Row key={item.id} item={item} instrument={instrument} format={format} />
              )
            );
          })}
        </ul>
      )}
      {transactions.length > shown && (
        <button
          type="button"
          className={`${BUTTON} mt-3`}
          onClick={() => setShown(shown + PAGE)}
        >
          Show {Math.min(PAGE, transactions.length - shown)} more
        </button>
      )}
      <Files canExport={transactions.length > 0} />
    </>
  );
}

function Row(props: {
  item: Transaction;
  instrument: Instrument;
  format: ReturnType<typeof amounts>;
}) {
  const { item, instrument, format } = props;
  const [confirming, setConfirming] = useState(false);
  const remove = useDeleteTrade();
  const date = day.format(new Date(`${item.traded_on}T00:00:00Z`));
  const name = `${item.side} of ${instrument.name} on ${date}`;
  return (
    <li className="flex flex-wrap items-center gap-x-4 gap-y-2 border-b border-line py-3 last:border-b-0">
      <div className="mr-auto min-w-0">
        <p>
          <span className="font-medium">{item.side === "buy" ? "Bought" : "Sold"}</span>{" "}
          {format.quantity(item.quantity, instrument)} of {instrument.name}
        </p>
        <p className="text-sm text-muted">
          {date}, {format.price(item.price, item.currency)} each.{" "}
          {item.side === "buy" ? "Paid" : "Received"}{" "}
          {format.price(item.amount, item.currency)}
          {Number(item.fee) > 0 &&
            (item.side === "buy" ? " including fees" : " after fees")}
        </p>
        {remove.isError && (
          <p role="alert" className="text-sm">
            Could not delete: {remove.error.message}.
          </p>
        )}
      </div>
      {confirming ? (
        <>
          <button
            type="button"
            autoFocus
            className={BUTTON}
            aria-label={`Confirm deleting ${name}`}
            disabled={remove.isPending}
            onClick={() =>
              remove.mutate(item.id, { onError: () => setConfirming(false) })
            }
          >
            Delete it
          </button>
          <button type="button" className={BUTTON} onClick={() => setConfirming(false)}>
            Keep
          </button>
        </>
      ) : (
        <button
          type="button"
          className={BUTTON}
          aria-label={`Delete ${name}`}
          onClick={() => setConfirming(true)}
        >
          Delete
        </button>
      )}
    </li>
  );
}

function Files({ canExport }: { canExport: boolean }) {
  const input = useRef<HTMLInputElement>(null);
  const upload = useImport();
  return (
    <div className="mt-4 flex flex-wrap items-center gap-3">
      {canExport && (
        <a href={EXPORT_URL} download className={BUTTON}>
          Export CSV
        </a>
      )}
      <button
        type="button"
        className={BUTTON}
        disabled={upload.isPending}
        onClick={() => input.current?.click()}
      >
        Import CSV
      </button>
      <input
        ref={input}
        type="file"
        accept=".csv,text/csv"
        hidden
        aria-label="CSV file"
        onChange={(event) => {
          const file = event.target.files?.[0];
          if (file) upload.mutate(file);
          // Lets the same file be chosen again after it is corrected.
          event.target.value = "";
        }}
      />
      <p role="status" className="text-sm">
        {upload.isSuccess &&
          `Added ${upload.data.added}. Already recorded: ${upload.data.already_recorded}.`}
        {upload.isError && `Nothing was imported: ${upload.error.message}.`}
      </p>
    </div>
  );
}
