/** The game layer of the study system: pure functions, no DOM and no clock. */
export { type StudyCalendar, studyCalendar, weeklyGoal } from "./calendar.ts";
export {
  addDays,
  type DayField,
  type DayRecord,
  dayOf,
  emptyDay,
  shiftDay,
  weekOf,
} from "./day.ts";
export { type GameStats, type Medal, type MedalId, medalIds, medalsOf } from "./medals.ts";
export { type Quest, type QuestId, questsDone, questsOf } from "./quests.ts";
export {
  type Act,
  chestXp,
  type DailyGoal,
  dailyGoals,
  defaultGoal,
  earn,
  type Level,
  levelOf,
  levelStart,
} from "./rules.ts";
export { maxFreezes, type Streak, streakOf } from "./streak.ts";
