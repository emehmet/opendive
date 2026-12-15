import { CommandBar } from "./components/CommandBar";
import { OverlayView } from "./components/OverlayView";

export function App() {
  const params = new URLSearchParams(window.location.search);
  const windowKind = params.get("window");

  if (windowKind === "overlay") {
    return <OverlayView />;
  }

  return <CommandBar />;
}

export default App;
