# Messages

English defines flat ICU message keys. All 11 locale files must have the same keys and placeholders. Use Intl for numbers, units, dates, and relative time. The URL selects the locale. Missing content falls back to English one key at a time. Never force a locale redirect.

Add keys with each new feature. Run `pnpm i18n:check` after changes. Keep controls at three words or fewer. Do not use em dashes. Content texts live in the content package.
