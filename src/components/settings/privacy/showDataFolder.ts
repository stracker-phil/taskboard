import { api } from "../../../api";
import { attempt } from "../../../state/requests";

/** Opens the folder with Taskboard's databases and settings in the Finder. */
export const showDataFolder = () => void attempt(api.runCommand("app:data"), "Could not open the data folder");
