import { defineConfig } from "@playwright/test";
import { base, independent } from "./playwright.config";

export default defineConfig({ ...base, testMatch: independent });
