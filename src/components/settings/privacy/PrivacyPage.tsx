import { StorageGroup } from "./StorageGroup";
import { UsageGroup } from "./UsageGroup";

/** Settings → Privacy & Data: where the Jira data lives, and the usage log. */
export function PrivacyPage() {
  return (
    <>
      <StorageGroup />
      <UsageGroup />
    </>
  );
}
