import { expect, test } from "../helpers/fixtures";
import { cliOk, listTasks, mainProject, nextTaskId, resetBoard, defaultAcceptanceBody } from "../helpers/cli";

// The phone selection of an epic (card #987); the PC board half moved to epic/move.spec.ts.

const laneOf = (id: number) => listTasks(mainProject).find((task) => task.id === id)?.taskStatus;

/** Epic MOVE with three Backlog cards, an epic LATER with one, and a card without an epic. */
function seedEpics() {
	resetBoard(mainProject);
	for (const id of ["MOVE", "LATER"]) {
		cliOk(mainProject, ["epic", "add", id, "--name", id, "--actor", "human"]);
	}
	const first = nextTaskId(mainProject);
	const plan = [
		["Move plan 1", "MOVE"],
		["Move plan 2", "MOVE"],
		["Move plan 3", "MOVE"],
		["Later plan", "LATER"],
		["Loose plan", null],
	] as const;
	for (const [title, epic] of plan) {
		const args = ["add", title, `--desc=${defaultAcceptanceBody}`, "--assignee", "ai", "--actor", "ai", "--backlog"];
		if (epic) args.push("--epic", epic);
		cliOk(mainProject, args);
	}
	return [0, 1, 2, 3, 4].map((offset) => first + offset);
}

const lanes = (ids: number[]) => ids.map(laneOf);

for (const width of [390, 767]) {
	test(`the phone selection groups the epic in one cell and sends it in one request in a ${width}px window`, async ({ page }) => {
		const ids = seedEpics();
		await page.setViewportSize({ width, height: 800 });
		await page.goto("/");
		await page.getByRole("tab", { name: "Backlog 5" }).click();
		await page.getByRole("button", { name: "Select cards" }).click();
		const cell = page.getByRole("checkbox", { name: "Select all cards of MOVE" });
		const box = await cell.boundingBox();
		expect(box?.width ?? 0).toBeGreaterThanOrEqual(44);
		expect(box?.height ?? 0).toBeGreaterThanOrEqual(44);
		await expect(page.getByRole("checkbox", { name: `Select #${ids[0]}` })).toHaveCount(0);
		await cell.click();
		await expect(cell).toBeChecked();
		await expect(page.getByText("3 cards will move (epic MOVE)")).toBeVisible();
		const bar = page.getByRole("region", { name: "Send selected cards" });
		await bar.getByRole("button", { name: "Send to Todo (3)" }).click();
		await expect.poll(() => lanes(ids)).toEqual(["todo", "todo", "todo", "backlog", "backlog"]);
		await expect(page.locator(".transient-notice")).toContainText("Epic MOVE: 3 cards moved to Todo");
	});
}
