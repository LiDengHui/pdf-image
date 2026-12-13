export function flyPageBetween(
  source: HTMLElement | null,
  target: HTMLElement | null,
): void {
  if (!source || !target) return;
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  if (typeof source.animate !== "function") return;

  const sourceRect = source.getBoundingClientRect();
  const targetRect = target.getBoundingClientRect();
  if (!sourceRect.width || !sourceRect.height || !targetRect.width) return;

  const clone = source.cloneNode(true) as HTMLElement;
  clone.classList.add("page-flight");
  clone.setAttribute("aria-hidden", "true");
  clone
    .querySelectorAll("[id]")
    .forEach((element) => element.removeAttribute("id"));
  Object.assign(clone.style, {
    position: "fixed",
    left: `${sourceRect.left}px`,
    top: `${sourceRect.top}px`,
    width: `${sourceRect.width}px`,
    height: `${sourceRect.height}px`,
    margin: "0",
    pointerEvents: "none",
    zIndex: "4500",
    transformOrigin: "center",
  });
  document.body.appendChild(clone);

  const deltaX =
    targetRect.left +
    targetRect.width / 2 -
    sourceRect.left -
    sourceRect.width / 2;
  const deltaY =
    targetRect.top +
    targetRect.height / 2 -
    sourceRect.top -
    sourceRect.height / 2;
  const arc = Math.min(32, Math.abs(deltaX) * 0.06 + 12);
  const animation = clone.animate(
    [
      { transform: "translate(0, 0) scale(1)", opacity: 0.94, offset: 0 },
      {
        transform: `translate(${deltaX * 0.52}px, ${deltaY * 0.52 - arc}px) scale(0.86)`,
        opacity: 0.78,
        offset: 0.52,
      },
      {
        transform: `translate(${deltaX}px, ${deltaY}px) scale(0.58)`,
        opacity: 0,
        offset: 1,
      },
    ],
    { duration: 380, easing: "cubic-bezier(0.2, 0, 0, 1)" },
  );
  const remove = () => clone.remove();
  animation.onfinish = remove;
  animation.oncancel = remove;
}
