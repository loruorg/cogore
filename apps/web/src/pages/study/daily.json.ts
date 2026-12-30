import questions from "../../../../../crates/common/src/outreach/calendar.json";

/**
 * One question for each UTC day, for the editor extension. Discord and Telegram post the same
 * one. The list starts at `first` and repeats after its last day (docs/telegram.md).
 */
export const GET = () => Response.json({ first: "2027-01-01", questions });
