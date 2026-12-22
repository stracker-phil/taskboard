import { HistoryButtons } from "@burrow/ui";
import { usePageAction } from "../commands/pageActions";
import { useNav, useTravel } from "../queries/sidebar";

/** Back and Forward through the active tab's places and issues, beside the traffic lights in every layout. */
export function NavArrows() {
  const { data: nav } = useNav();
  const travel = useTravel();
  const canBack = nav?.canBack ?? false;
  const canForward = nav?.canForward ?? false;
  usePageAction("history.back", canBack ? () => void travel("back") : null);
  usePageAction("history.forward", canForward ? () => void travel("forward") : null);
  return (
    <div className="nav-arrows">
      <HistoryButtons back="history.back" forward="history.forward" canBack={canBack} canForward={canForward} />
    </div>
  );
}
