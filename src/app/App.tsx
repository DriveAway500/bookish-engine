import { Providers } from "./Providers";
import { EventsBridge } from "./EventsBridge";
import { Bootstrap } from "./Bootstrap";

export default function App() {
  return (
    <Providers>
      <EventsBridge />
      <Bootstrap />
    </Providers>
  );
}
