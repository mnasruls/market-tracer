import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import type { Instrument } from "../../api/types";
import { instruments } from "../../test/fixtures";
import { AlertForm } from "./AlertForm";

afterEach(() => vi.unstubAllGlobals());

function show(status: number, reply: object) {
  const fetch = vi.fn(() =>
    Promise.resolve(new Response(JSON.stringify(reply), { status })),
  );
  vi.stubGlobal("fetch", fetch);
  render(
    <QueryClientProvider client={new QueryClient()}>
      <AlertForm instrument={instruments[0] as Instrument} />
    </QueryClientProvider>,
  );
  return fetch;
}

it("shows what will happen, then creates the alert", async () => {
  const fetch = show(201, { disarmed_at: null });
  expect(screen.getByRole("button", { name: "Create alert" })).toBeDisabled();
  await userEvent.selectOptions(screen.getByLabelText("When the price"), "Falls to");
  await userEvent.type(screen.getByLabelText("Price (IDR)"), "2.900");
  expect(screen.getByText(/falls to Rp2,900 or lower/)).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "Create alert" }));
  expect(await screen.findByText("Alert created.")).toBeInTheDocument();
  expect(fetch).toHaveBeenCalledWith(
    "/api/v1/alerts",
    expect.objectContaining({
      method: "POST",
      body: JSON.stringify({
        symbol: "BBRI",
        condition: "below",
        target: "2900",
        note: "",
      }),
    }),
  );
});

it("keeps the input and explains a failure", async () => {
  show(409, { error: "the maximum of 50 alerts is reached" });
  await userEvent.type(screen.getByLabelText("Price (IDR)"), "3000");
  await userEvent.click(screen.getByRole("button", { name: "Create alert" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("maximum of 50 alerts");
  expect(screen.getByLabelText("Price (IDR)")).toHaveValue("3000");
});
