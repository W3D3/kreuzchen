import "@fontsource/atkinson-hyperlegible/400.css";
import "@fontsource/atkinson-hyperlegible/700.css";
import "@fontsource/ibm-plex-mono/400.css";
import "./app.css";
import { mount } from "svelte";
import { applyTheme, loadTheme } from "./lib/theme";
import { applyResultColors } from "./lib/colors";
import { resultColors } from "./lib/settings";
import App from "./App.svelte";

// Before mounting, so the first paint already has the chosen theme.
applyTheme(document.documentElement, loadTheme());
applyResultColors(document.documentElement, resultColors.load());

export default mount(App, { target: document.getElementById("app")! });
