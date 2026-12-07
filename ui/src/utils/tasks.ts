import { computed, reactive } from "vue";

export type TaskStatus =
  | "queued"
  | "running"
  | "success"
  | "error"
  | "cancelled";

export interface TaskLog {
  at: number;
  text: string;
}

export interface Task {
  id: number;
  kind: string;
  title: string;
  status: TaskStatus;
  progress?: number;
  stage?: string;
  detail?: string;
  output?: string | null;
  error?: string | null;
  createdAt: number;
  finishedAt?: number;
  logs: TaskLog[];
  run: (signal: { cancelled: boolean }) => Promise<unknown>;
}

export interface TaskInput {
  kind: string;
  title: string;
  run: (signal: { cancelled: boolean }) => Promise<unknown>;
}

const MAX_LOGS = 60;
const keepFinished = 5;

let nextId = 1;

export const tasks = reactive<Task[]>([]);

export const activeTask = computed(
  () => tasks.find((task) => task.status === "running") ?? null,
);

export const queuedCount = computed(
  () => tasks.filter((task) => task.status === "queued").length,
);

export const runningCount = computed(
  () => tasks.filter((task) => task.status === "running").length,
);

export const recentTasks = computed(() =>
  [...tasks].sort(
    (a, b) => (b.finishedAt ?? b.createdAt) - (a.finishedAt ?? a.createdAt),
  ),
);

export const isBusy = computed(() =>
  tasks.some((task) => task.status === "running" || task.status === "queued"),
);

export function taskLog(task: Task, text: string) {
  task.logs.push({ at: Date.now(), text });
  if (task.logs.length > MAX_LOGS)
    task.logs.splice(0, task.logs.length - MAX_LOGS);
}

export function progressInto(
  task: Task,
  payload: { stage?: string; detail?: string; progress?: number },
) {
  task.stage = payload.stage ?? task.stage;
  task.detail = payload.detail ?? task.detail;
  if (typeof payload.progress === "number") task.progress = payload.progress;
}

function trimFinished() {
  const finished = tasks.filter(
    (task) =>
      task.status === "success" ||
      task.status === "error" ||
      task.status === "cancelled",
  );
  const extra = finished.length - keepFinished;
  if (extra <= 0) return;
  const doomed = new Set(
    finished
      .sort((a, b) => (a.finishedAt ?? 0) - (b.finishedAt ?? 0))
      .slice(0, extra)
      .map((task) => task.id),
  );
  for (let i = tasks.length - 1; i >= 0; i -= 1) {
    if (doomed.has(tasks[i].id)) tasks.splice(i, 1);
  }
}

/** 当前正在执行的任务；进度事件只更新它，避免多任务串台。 */
function current(): Task | null {
  return tasks.find((task) => task.status === "running") ?? null;
}

const cancelSignals = new Map<number, { cancelled: boolean }>();

/** 取消排队中或执行中的任务；执行中的任务会在下一个检查点退出。 */
export async function cancelTask(id: number) {
  const task = tasks.find((item) => item.id === id);
  if (!task) return;
  if (task.status === "queued") {
    task.status = "cancelled";
    task.finishedAt = Date.now();
    taskLog(task, "已取消（未执行）");
    return;
  }
  const signal = cancelSignals.get(id);
  if (signal) signal.cancelled = true;
  if ("__TAURI_INTERNALS__" in window) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("cancel_task").catch(() => undefined);
  }
}

let draining = false;

async function drain() {
  if (draining) return;
  draining = true;
  try {
    for (;;) {
      const next = tasks.find((task) => task.status === "queued");
      if (!next) break;
      next.status = "running";
      const signal = { cancelled: false };
      cancelSignals.set(next.id, signal);
      next.progress = undefined;
      next.stage = undefined;
      next.detail = undefined;
      taskLog(next, `开始执行 ${next.kind}`);

      try {
        const result = await next.run(signal);
        if (signal.cancelled) {
          next.status = "cancelled";
          taskLog(next, "已取消");
          continue;
        }
        next.status = "success";
        next.progress = 1;
        if (typeof result === "string" && result) next.output = result;
        taskLog(next, "执行完成");
      } catch (error: any) {
        if (signal.cancelled) {
          next.status = "cancelled";
          taskLog(next, "已取消");
        } else {
          const message =
            typeof error === "string" ? error : error?.message || String(error);
          next.status = "error";
          next.error = message;
          taskLog(next, `执行失败：${message}`);
        }
      } finally {
        next.finishedAt = Date.now();
        trimFinished();
      }
    }
  } finally {
    draining = false;
  }
}

/** 提交任务：立刻入队并返回任务对象，调用方无需等待。 */
export function submitTask(input: TaskInput): Task {
  const task: Task = {
    id: nextId++,
    kind: input.kind,
    title: input.title,
    status: "queued",
    output: null,
    error: null,
    createdAt: Date.now(),
    logs: [],
    run: input.run,
  };
  tasks.push(task);
  void drain();
  return task;
}

/** 供进度事件使用：写入当前运行任务的进度与日志。 */
export function applyProgress(payload: {
  stage?: string;
  detail?: string;
  progress?: number;
}) {
  const task = current();
  if (!task) return;
  progressInto(task, payload);
  const text = payload.detail
    ? `${payload.stage ?? ""} ${payload.detail}`.trim()
    : payload.stage;
  if (text) taskLog(task, text);
}

export function taskById(id: number): Task | undefined {
  return tasks.find((task) => task.id === id);
}

export function removeTask(id: number) {
  const index = tasks.findIndex((task) => task.id === id);
  if (index >= 0 && tasks[index].status !== "running") tasks.splice(index, 1);
}
