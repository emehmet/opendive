import { CommandBar } from "./components/CommandBar";
import { OverlayView } from "./components/OverlayView";
import { SettingsWindow } from "./components/SettingsWindow";

export function App() {
  const params = new URLSearchParams(window.location.search);
  const windowKind = params.get("window");

  if (windowKind === "overlay") {
    return <OverlayView />;
  }
  if (windowKind === "settings") {
    return <SettingsWindow />;
  }

  return <CommandBar />;
}

export default App;
