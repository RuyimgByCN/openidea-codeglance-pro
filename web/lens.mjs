const headerEl = document.getElementById("overlay-header");
const linesEl = document.getElementById("overlay-lines");

let lastAnchor = "";
let lastHeight = 0;

function appendColoredText(container, dedented, trimOffset, spans) {
  if (!dedented) {
    container.textContent = " ";
    return;
  }
  let cursor = 0;
  const maxEnd = trimOffset + dedented.length;
  for (const span of spans) {
    const from = Math.max(trimOffset, span.from) - trimOffset;
    const to = Math.min(maxEnd, span.to) - trimOffset;
    if (to <= cursor || from >= dedented.length) continue;
    if (from > cursor) {
      container.appendChild(document.createTextNode(dedented.slice(cursor, from)));
    }
    const seg = document.createElement("span");
    seg.style.color = span.color;
    seg.textContent = dedented.slice(Math.max(cursor, from), to);
    container.appendChild(seg);
    cursor = Math.max(cursor, to);
  }
  if (cursor < dedented.length) {
    container.appendChild(document.createTextNode(dedented.slice(cursor)));
  }
}

function renderPayload(msg) {
  headerEl.textContent = "";
  const title = document.createElement("span");
  title.textContent = msg.fileName ? `${msg.fileName} : L${msg.focusLine + 1}` : `L${msg.focusLine + 1}`;
  headerEl.appendChild(title);

  if (msg.regionLabel) {
    const reg = document.createElement("span");
    reg.className = "lens-region";
    reg.textContent = msg.regionLabel;
    headerEl.appendChild(reg);
  }

  linesEl.textContent = "";
  const items = Array.isArray(msg.items) ? msg.items : [];
  for (const item of items) {
    const rowEl = document.createElement("div");
    rowEl.className = item.isFocus ? "lens-row overlay-row is-focus" : "lens-row overlay-row";

    const lnEl = document.createElement("span");
    lnEl.className = "lens-ln overlay-ln";
    lnEl.textContent = String(item.line + 1);
    rowEl.appendChild(lnEl);

    const codeEl = document.createElement("span");
    codeEl.className = "lens-code";
    const spans = Array.isArray(item.spans) ? item.spans : null;
    if (spans && spans.length && msg.renderMode === "syntax") {
      appendColoredText(codeEl, item.text, item.trim || 0, spans);
    } else {
      codeEl.textContent = item.text || " ";
    }
    rowEl.appendChild(codeEl);
    linesEl.appendChild(rowEl);
  }

  const anchor = msg.anchor === "bottom-right" ? "bottom-right" : "top-right";
  const desiredHeight = Math.max(84, Math.min(460, 32 + items.length * 18));
  if (
    window.openidea &&
    window.openidea.overlay &&
    (anchor !== lastAnchor || Math.abs(desiredHeight - lastHeight) >= 8)
  ) {
    lastAnchor = anchor;
    lastHeight = desiredHeight;
    void window.openidea.overlay.place({ anchor, width: 520, height: desiredHeight });
  }
}

if (window.openidea && window.openidea.onMessage) {
  window.openidea.onMessage((raw) => {
    try {
      const msg = JSON.parse(raw);
      if (msg && msg.op === "lens-show") {
        renderPayload(msg);
      }
    } catch {
      // Ignore unrelated messages.
    }
  });
}
