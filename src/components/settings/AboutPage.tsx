import { AboutPage as BurrowAboutPage, DataFolderRow, LogFolderRow } from "@burrow/ui";
import { api } from "../../api";
import { useAppInfo } from "../../queries/useAppInfo";
import { attempt } from "../../state/requests";
import { showDataFolder } from "./privacy/showDataFolder";
import appIconUrl from "../../../src-tauri/icons/128x128.png";

const appIcon = <img src={appIconUrl} alt="" />;

/** Settings → About: the app icon, the version, and the folders a bug report or a privacy check looks at. */
export function AboutPage() {
  const { data } = useAppInfo();
  return (
    <BurrowAboutPage name={data?.name ?? "Taskboard"} version={data?.version ?? ""} icon={appIcon}>
      <DataFolderRow description="Your setup and, unless the Jira data stays in memory, the cache." onShow={showDataFolder} />
      <LogFolderRow appName="Taskboard" onOpen={() => void attempt(api.openLogFolder(), "Could not open the log folder")} />
    </BurrowAboutPage>
  );
}
