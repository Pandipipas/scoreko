export function isSamplePreviewMode(): boolean {
  if (typeof window === 'undefined') return false;
  return new URLSearchParams(window.location.search).get('preview') === 'sample';
}

export function fitText(
  container: HTMLElement | null,
  textElement: HTMLElement | null,
  maxSize: number,
  minSize = 1,
): void {
  if (!container || !textElement || container.clientWidth <= 0 || container.clientHeight <= 0) {
    return;
  }

  let low = minSize;
  let high = maxSize;
  let optimal = minSize;

  while (low <= high) {
    const mid = Math.floor((low + high) / 2);
    textElement.style.fontSize = `${mid}px`;

    const overflowsWidth = textElement.scrollWidth > container.clientWidth;
    const overflowsHeight = textElement.scrollHeight > container.clientHeight;

    if (overflowsWidth || overflowsHeight) {
      high = mid - 1;
    } else {
      optimal = mid;
      low = mid + 1;
    }
  }

  textElement.style.fontSize = `${optimal}px`;
}
