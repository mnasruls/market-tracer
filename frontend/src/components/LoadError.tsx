export function LoadError({ what, onRetry }: { what: string; onRetry: () => void }) {
  return (
    <div className="rounded-xl border border-line bg-surface p-8 text-center">
      <p>Could not load {what}.</p>
      <button
        type="button"
        onClick={onRetry}
        className="mt-4 rounded-lg border border-line px-4 py-2 font-medium hover:bg-raised"
      >
        Try again
      </button>
    </div>
  );
}
