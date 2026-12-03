(() => {
  const tags =
    "a abbr b blockquote br caption cite code dd del details div dl dt em figcaption figure h1 h2 h3 h4 h5 h6 hr i img kbd li mark ol p pre s samp small span strong sub summary sup table tbody td th thead tr u ul"
      .split(" ");
  function content(input) {
    const fragment = DOMPurify.sanitize(input, {
      ALLOWED_TAGS: tags,
      ALLOWED_ATTR: ["href", "src", "alt", "title", "colspan", "rowspan", "start", "open", "align"],
      ALLOW_DATA_ATTR: false,
      ALLOW_ARIA_ATTR: false,
      RETURN_DOM_FRAGMENT: true,
    });
    for (const link of fragment.querySelectorAll("a[href]")) {
      if (/^(https?:\/\/|mailto:)/i.test(link.getAttribute("href"))) {
        link.target = "_blank";
        link.rel = "noopener noreferrer";
      } else link.removeAttribute("href");
    }
    for (const img of fragment.querySelectorAll("img")) {
      if (
        !/^(https?:\/\/|data:image\/(?:png|jpeg|gif|webp);base64,)/i.test(img.getAttribute("src") || "")
      ) img.removeAttribute("src");
      img.loading = "lazy";
      img.referrerPolicy = "no-referrer";
    }
    return fragment;
  }
  function messageHTML(value) {
    const text = String(value ?? "");
    const parsed = marked.parse(text, { gfm: true, breaks: true, async: false });
    // Keep fenced HTML as source with a separate, sanitized document preview.
    const input = document.createElement("template");
    input.innerHTML = parsed;
    const hasPreview = [...input.content.querySelectorAll("pre > code")].map((code) =>
      code.classList.contains("language-html")
    );
    const wrapper = document.createElement("div");
    wrapper.className = "pd-prose";
    wrapper.append(content(parsed));
    wrapper.querySelectorAll("pre > code").forEach((code, index) => {
      if (!hasPreview[index]) return;
      const preview = document.createElement("details"),
        label = document.createElement("summary"),
        doc = document.createElement("div");
      label.textContent = "HTML 미리보기";
      preview.className = "pd-html-preview";
      doc.append(content(code.textContent));
      preview.append(label, doc);
      code.parentElement.after(preview);
    });
    wrapper.querySelectorAll("table").forEach((table) => {
      const scroll = document.createElement("div");
      scroll.className = "pd-table-scroll";
      table.replaceWith(scroll);
      scroll.append(table);
    });
    return wrapper.outerHTML;
  }
  window.PaneMessage = { messageHTML };
})();
