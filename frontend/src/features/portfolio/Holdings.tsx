import { Link } from "react-router";
import type { Holding } from "../../api/portfolio";
import type { Instrument } from "../../api/types";
import { StatusBadge } from "../../components/StatusBadge";
import { TrendIcon } from "../../components/TrendIcon";
import { direction, formatAsOf, formatSigned } from "../../lib/format";
import { useNow } from "../../lib/useNow";
import type { amounts } from "./amounts";

type Format = ReturnType<typeof amounts>;

const COLOR = { up: "text-up", down: "text-down", flat: "text-muted" };

/** A gain or loss with an arrow, so direction never depends on color alone. */
export function Gain(props: { value: string; pct?: string | null; format: Format }) {
  const trend = direction(props.value);
  return (
    <span className={`figures inline-flex items-center gap-1.5 ${COLOR[trend]}`}>
      <TrendIcon trend={trend} />
      {props.format.signedRupiah(props.value)}
      {props.pct != null && <span>{formatSigned(props.pct, 2)}%</span>}
    </span>
  );
}

export function Holdings(props: {
  holdings: Holding[];
  instruments: Instrument[];
  format: Format;
}) {
  return (
    <ul className="rounded-xl border border-line bg-surface px-4 sm:px-5">
      {props.holdings.map((holding) => {
        const instrument = props.instruments.find(
          (item) => item.symbol === holding.symbol,
        );
        return (
          instrument && (
            <Row
              key={holding.symbol}
              holding={holding}
              instrument={instrument}
              format={props.format}
            />
          )
        );
      })}
    </ul>
  );
}

function Row(props: { holding: Holding; instrument: Instrument; format: Format }) {
  const { holding, instrument, format } = props;
  const now = useNow();
  const { valuation, average_cost_native: average } = holding;
  const foreign = instrument.currency !== "IDR";
  return (
    <li className="grid gap-x-6 gap-y-3 border-b border-line py-4 last:border-b-0 md:grid-cols-[1.3fr_1fr_1.3fr]">
      <div className="min-w-0">
        <p className="flex flex-wrap items-center gap-2">
          <Link to={`/asset/${holding.symbol}`} className="font-medium hover:text-gold">
            {instrument.name}
          </Link>
          {valuation && <StatusBadge status={valuation.status} />}
        </p>
        <p className="mt-1 text-sm text-muted">
          {average === null ? (
            "All sold"
          ) : (
            <>
              {format.quantity(holding.quantity, instrument)}, average cost{" "}
              {format.price(average, instrument.currency)}
            </>
          )}
        </p>
      </div>
      {average === null ? (
        <div />
      ) : valuation ? (
        <>
          <div>
            <p className="figures font-medium">{format.rupiah(valuation.value)}</p>
            <div className="mt-2 flex items-center gap-2 text-xs text-muted">
              <div className="h-1.5 w-24 rounded-full bg-raised" aria-hidden="true">
                <div
                  className="h-full rounded-full bg-gold"
                  style={{ width: `${valuation.share_pct}%` }}
                />
              </div>
              {Number(valuation.share_pct).toFixed(1)}% of portfolio
            </div>
            <p className="mt-1 text-xs text-muted">
              Price time {formatAsOf(valuation.as_of, now)}
            </p>
          </div>
          <div className="text-sm">
            <Gain
              value={valuation.unrealized}
              pct={valuation.unrealized_pct}
              format={format}
            />
            {foreign && (
              <p className="mt-1 text-xs text-muted">
                Price {format.signedRupiah(valuation.price_gain)}, currency{" "}
                {format.signedRupiah(valuation.currency_gain)}
              </p>
            )}
            <Realized holding={holding} format={format} />
          </div>
        </>
      ) : (
        <p className="text-sm text-muted">Waiting for a price</p>
      )}
      {!valuation && <Realized holding={holding} format={format} />}
    </li>
  );
}

function Realized({ holding, format }: { holding: Holding; format: Format }) {
  if (Number(holding.realized) === 0) return null;
  return (
    <p className="mt-1 text-xs text-muted">
      From sales: {format.signedRupiah(holding.realized)}
    </p>
  );
}
