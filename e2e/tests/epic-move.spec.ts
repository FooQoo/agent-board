import type { Locator, Page } from "@playwright/test";
import { expect, test } from "../helpers/fixtures";
import { rapOk, listTasks, mainProject, nextTaskId, resetBoard, defaultAcceptanceBody } from "../helpers/rap";
import { resetPreferences } from "../helpers/preferences";

// When a person sends a Backlog card to Todo, the other Backlog cards of its epic go with it in one request.
test.beforeEach(() => resetPreferences());
test.afterEach(() => resetPreferences());

const laneOf = (id: number) => listTasks(mainProject).find((task) => task.id === id)?.taskStatus;

/** Epic MOVE with three Backlog cards, an epic LATER with one, and a card without an epic. */
function seedEpics() {
	resetBoard(mainProject);
	for (const id of ["MOVE", "LATER"]) {
		rapOk(mainProject, ["epic", "add", id, "--name", id, "--actor", "human"]);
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
		rapOk(mainProject, args);
	}
	return [0, 1, 2, 3, 4].map((offset) => first + offset);
}

const lanes = (ids: number[]) => ids.map(laneOf);

test("the PC board moves the whole epic picked as one cell, in one request, and names it in a notice", async ({ page }) => {
	const ids = seedEpics();
	await page.setViewportSize({ width: 1280, height: 900 });
	await page.goto("/");
	const backlog = page.getByRole("region", { name: "Backlog" });
	await backlog.getByRole("button", { name: "Select cards to send to Todo" }).click();
	// The epic is one merged cell: the press target is at least 44px.
	const cell = backlog.getByRole("checkbox", { name: "Select all cards of MOVE" });
	const box = await cell.boundingBox();
	expect(box?.width ?? 0).toBeGreaterThanOrEqual(44);
	expect(box?.height ?? 0).toBeGreaterThanOrEqual(44);

	// The epic's cards have no check of their own: pressing a card picks its whole epic.
	await expect(backlog.getByRole("checkbox", { name: `Select #${ids[1]}` })).toHaveCount(0);
	await backlog.getByRole("button", { name: /Move plan 2/ }).click();
	await expect(cell).toBeChecked();
	await expect(backlog.getByText("3 cards will move (epic MOVE)")).toBeVisible();
	const requests: string[] = [];
	page.on("request", (request) => {
		if (request.method() === "POST" && /\/tasks(\/\d+)?\/send$/.test(request.url())) requests.push(request.url());
	});
	await backlog.getByRole("button", { name: "Send to Todo (3)" }).click();
	await expect.poll(() => lanes(ids)).toEqual(["todo", "todo", "todo", "backlog", "backlog"]);
	expect(requests).toHaveLength(1);
	await expect(page.locator(".transient-notice")).toContainText("Epic MOVE: 3 cards moved to Todo");
});

test("a card without an epic goes alone, and the epic cell picks and clears its whole epic", async ({ page }) => {
	const ids = seedEpics();
	await page.setViewportSize({ width: 1280, height: 900 });
	await page.goto("/");
	const backlog = page.getByRole("region", { name: "Backlog" });
	await backlog.getByRole("button", { name: "Select cards to send to Todo" }).click();
	const cell = backlog.getByRole("checkbox", { name: "Select all cards of MOVE" });
	await cell.click();
	await expect(cell).toBeChecked();
	await expect(backlog.getByText("3 cards will move (epic MOVE)")).toBeVisible();
	await cell.click();
	await expect(cell).not.toBeChecked();
	// The card without an epic keeps its own check and goes alone.
	await backlog.getByRole("checkbox", { name: `Select #${ids[4]}` }).click();
	await expect(backlog.getByText("1 card will move")).toBeVisible();
	await backlog.getByRole("button", { name: "Send to Todo (1)" }).click();
	await expect.poll(() => lanes(ids)).toEqual(["backlog", "backlog", "backlog", "backlog", "todo"]);
	await expect(page.locator(".transient-notice")).toHaveCount(0);
});

test("dragging one epic card to Todo moves its epic with it, and two epics are both named", async ({ page }) => {
	const ids = seedEpics();
	await page.setViewportSize({ width: 1280, height: 900 });
	await page.goto("/");
	await expect(page.getByRole("region", { name: "Backlog" }).locator(".lane-header__count")).toHaveText("5");
	const source = await settledBox(page.getByRole("region", { name: "Backlog" }).getByRole("button", { name: /Move plan 2/ }));
	const target = await settledBox(page.getByRole("region", { name: "Todo" }));
	await page.mouse.move(source.x + source.width / 2, source.y + source.height / 2);
	await page.mouse.down();
	await page.mouse.move(source.x + source.width / 2 + 20, source.y + source.height / 2 + 20, { steps: 5 });
	await page.mouse.move(target.x + target.width / 2, target.y + 200, { steps: 15 });
	await page.mouse.up();
	await expect.poll(() => lanes(ids)).toEqual(["todo", "todo", "todo", "backlog", "backlog"]);
	await expect(page.locator(".transient-notice")).toContainText("Epic MOVE: 3 cards moved to Todo");
	// The card that was dragged says a person sent it; each card that came along has one entry that says why.
	const reasons = (id: number) =>
		JSON.parse(rapOk(mainProject, ["show", String(id), "--json"]).stdout).task.history.map((entry: { reason: string }) => entry.reason);
	const series = (id: number) => reasons(id).filter((reason: string) => reason.includes("as part of the epic's series"));
	expect(series(ids[0])).toHaveLength(1);
	expect(series(ids[2])).toHaveLength(1);
	expect(series(ids[1])).toHaveLength(0);
	await sendFromDetails(page, "Later plan");
	await expect.poll(() => lanes(ids)).toEqual(["todo", "todo", "todo", "todo", "backlog"]);
});

/** The box of an element once its place has stayed the same for a moment (the band above the lanes may still push it down). */
async function settledBox(locator: Locator) {
	let last = await locator.boundingBox();
	for (let attempt = 0; attempt < 20; attempt++) {
		await locator.page().waitForTimeout(150);
		const now = await locator.boundingBox();
		if (now && last && now.x === last.x && now.y === last.y && now.width === last.width && now.height === last.height) return now;
		last = now;
	}
	throw new Error("the element did not settle");
}

/** The details' button is a person's move of one card too. */
async function sendFromDetails(page: Page, title: string) {
	await page.getByRole("region", { name: "Backlog" }).getByRole("button", { name: new RegExp(title) }).click();
	await page.getByRole("button", { name: "Send to Todo", exact: true }).click();
}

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
