import userEvent from "@testing-library/user-event";

/** A ⌘-click on `element`: a link opens in a new tab behind the shown one. */
export async function metaClick(element: Element) {
  const user = userEvent.setup();
  await user.keyboard("{Meta>}");
  await user.click(element);
  await user.keyboard("{/Meta}");
}

/** A ⇧⌘-click on `element`: a link opens in a new tab that is shown. */
export async function metaShiftClick(element: Element) {
  const user = userEvent.setup();
  await user.keyboard("{Meta>}{Shift>}");
  await user.click(element);
  await user.keyboard("{/Shift}{/Meta}");
}
