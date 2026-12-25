import type { EventStream } from "../api/quoteStore";

type Handler = (event: MessageEvent<string>) => void;

/** Stands in for EventSource. */
export class FakeStream implements EventStream {
  readyState = 1;
  closed = false;
  private handlers = new Map<string, Handler>();

  addEventListener(type: string, handler: Handler) {
    this.handlers.set(type, handler);
  }

  close() {
    this.closed = true;
  }

  send(type: string, data?: unknown) {
    this.handlers.get(type)?.(new MessageEvent(type, { data: JSON.stringify(data) }));
  }
}
