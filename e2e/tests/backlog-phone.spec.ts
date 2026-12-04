import { expect, test } from "../helpers/fixtures";
import { cliOk, listTasks, mainProject, nextTaskId, resetBoard, defaultAcceptanceBody } from "../helpers/cli";

// The phone screen of the Backlog lane (card #987). The PC board half of this spec moved to board/backlog.spec.ts.

const laneOf = (id: number) => listTasks(mainProject).find((task) => task.id === id)?.taskStatus;

/** Three plans in the Backlog; the second has an open question. */
function seedBacklog() {
	resetBoard(mainProject);
	const first = nextTaskId(mainProject);
	const ids = [first, first + 1, first + 2];
	for (const [index, id] of ids.entries()) {
		cliOk(mainProject, ["add", `Backlog plan ${index + 1}`, `--desc=${defaultAcceptanceBody}`, "--assignee", "ai", "--actor", "ai", "--backlog"]);
		expect(laneOf(id)).toBe("backlog");
	}
	cliOk(mainProject, [
		"message", "ask", "--actor", "ai", "--no-wait", "--kind", "decision", "--task", String(ids[1]), "--questions-json",
		JSON.stringify({ questions: [{ body: "Which release name should the plan use?" }] }),
	]);
	return ids;
}

for (const width of [767, 390]) {
	test(`the phone screen sends the picked Backlog cards to Todo in a ${width}px window`, async ({ page }) => {
		const [a, b, c] = seedBacklog();
		await page.setViewportSize({ width, height: 800 });
		await page.goto("/");
		await expect(page.getByRole("tab", { name: "Backlog 3" })).toBeVisible();
		await page.getByRole("tab", { name: "Backlog 3" }).click();
		await expect(page.getByText("Open question")).toBeVisible();
		await page.getByRole("button", { name: "Select cards" }).click();
		await page.getByRole("checkbox", { name: `Select #${a}` }).click();
		await page.getByRole("checkbox", { name: `Select #${b}` }).click();
		// The selection mode is a short, non-modal bottom drawer holding Cancel and Send; the count is in the send button.
		const bar = page.getByRole("region", { name: "Send selected cards" });
		await expect(bar.getByRole("status")).toHaveText("2 selected");
		// The sheet slides up for a moment: measure once it has stopped.
		await expect
			.poll(async () => {
				const [button, dock] = await Promise.all([
					bar.getByRole("button", { name: "Send to Todo (2)" }).boundingBox(),
					page.locator(".phone-nav").boundingBox(),
				]);
				return (button?.y ?? 9999) + (button?.height ?? 0) <= (dock?.y ?? 0);
			})
			.toBe(true);
		const [cancel, send, nav] = await Promise.all([
			bar.getByRole("button", { name: "Cancel" }).boundingBox(),
			bar.getByRole("button", { name: "Send to Todo (2)" }).boundingBox(),
			page.locator(".phone-nav").boundingBox(),
		]);
		// The buttons share a row, sit inside the sheet's side margins, and end above the bottom bar.
		expect(Math.abs((cancel?.y ?? 0) - (send?.y ?? 1))).toBeLessThan(2);
		expect(cancel?.x ?? 0).toBeGreaterThanOrEqual(12);
		expect((send?.x ?? 0) + (send?.width ?? 0)).toBeLessThanOrEqual(width - 12);
		expect((send?.y ?? 0) + (send?.height ?? 0)).toBeLessThanOrEqual(nav?.y ?? 0);
		// #b has an open question: the sheet names it, and sending waits for the check.
		await bar.getByRole("button", { name: "Send to Todo (2)" }).click();
		const sheet = page.getByRole("dialog", { name: "Send to Todo" });
		await expect(sheet.getByRole("alert")).toContainText(`#${b}`);
		await sheet.getByRole("checkbox").check();
		await sheet.getByRole("button", { name: "Send to Todo" }).click();
		await expect.poll(() => [laneOf(a), laneOf(b), laneOf(c)]).toEqual(["todo", "todo", "backlog"]);
		await expect(page.getByRole("tab", { name: "Backlog 1" })).toBeVisible();
		await expect(bar).toHaveCount(0);
		await expect(page.locator(".transient-notice")).toHaveCount(0);
	});
}
