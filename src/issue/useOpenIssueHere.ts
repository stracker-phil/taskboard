import { useNav } from "../queries/sidebar";
import { useStore } from "../state/store";

/** Opens an issue in the Issue view: on top of the one shown (back returns to it), else over the current view. */
export function useOpenIssueHere() {
  const { data: nav } = useNav();
  return (id: string) => {
    const { issueView, openRelated, openIssue } = useStore.getState();
    if (issueView) openRelated(id);
    else if (nav?.location) openIssue(id, { listId: nav.location.listId, viewId: nav.location.viewId });
  };
}
