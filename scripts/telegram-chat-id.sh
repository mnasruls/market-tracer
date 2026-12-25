#!/bin/sh
# Prints the chat ID of everyone who recently wrote to your bot.
# Usage: scripts/telegram-chat-id.sh [.env or backend/.env]
set -eu
cd "$(dirname "$0")/.."
file="${1:-.env}"
token=$(sed -n 's/^TELEGRAM_BOT_TOKEN=//p' "$file" | tail -n 1)
if [ -z "$token" ]; then
    echo "TELEGRAM_BOT_TOKEN is empty in $file" >&2
    exit 1
fi
# The URL goes through standard input, so the token is not in the process list.
reply=$(printf 'url = "https://api.telegram.org/bot%s/getUpdates"\n' "$token" | curl -sS --max-time 15 --config -)
case "$reply" in
    *'"ok":true'*) ;;
    *) echo "Telegram rejected the token. Copy it again from @BotFather." >&2; exit 1 ;;
esac
ids=$(printf '%s' "$reply" | grep -oE '"chat":\{"id":-?[0-9]+' | grep -oE -- '-?[0-9]+$' | sort -u)
if [ -z "$ids" ]; then
    echo "No messages yet. Open your bot in Telegram, send it any message, and run this again." >&2
    exit 1
fi
echo "$ids"
