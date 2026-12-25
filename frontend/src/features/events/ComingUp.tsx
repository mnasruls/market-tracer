import { useQuery } from "@tanstack/react-query";
import { eventsQuery } from "../../api/events";
import type { Instrument } from "../../api/types";
import { LoadError } from "../../components/LoadError";
import { EventForm } from "./EventForm";
import { EventList } from "./EventList";

/** Upcoming dates for the whole dashboard, or for one asset. */
export function ComingUp(props: {
  instruments: Instrument[];
  asset?: Instrument;
  canAdd?: boolean;
}) {
  const { instruments, asset, canAdd = false } = props;
  const calendar = useQuery(eventsQuery(asset?.symbol));
  const stock = asset?.asset_class === "id_bank" || asset?.asset_class === "us_stock";
  return (
    <section aria-labelledby="events-heading" className="mt-9">
      <h2 id="events-heading" className="mb-3 text-lg font-semibold">
        Coming up
      </h2>
      {calendar.data ? (
        <EventList
          calendar={calendar.data}
          instruments={instruments}
          linkAssets={!asset}
        />
      ) : calendar.isError ? (
        <LoadError what="the calendar" onRetry={() => void calendar.refetch()} />
      ) : (
        // About as tall as four cards, so the page does not jump.
        <div className="h-[640px] rounded-xl bg-surface sm:h-[340px] lg:h-[250px]" />
      )}
      {asset && stock && canAdd && <EventForm instrument={asset} />}
    </section>
  );
}
