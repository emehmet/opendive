import { CommandBar } from "./components/CommandBar";
import { OverlayView } from "./components/OverlayView";
import { StopPill } from "./components/StopPill";

export function App() {
  const params = new URLSearchParams(window.location.search);
  const windowKind = params.get("window");

  if (windowKind === "overlay") {
    return <OverlayView />;
  }
  if (windowKind === "stop") {
    return <StopPill />;
  }

  return <CommandBar />;
}

export default App;
