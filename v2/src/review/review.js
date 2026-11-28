(function () {
  var root = document.getElementById("review-root");
  var boot = document.getElementById("review-boot");
  if (!root || !boot) return;

  var data = {};
  try {
    data = JSON.parse(boot.textContent || "{}") || {};
  } catch (err) {
    data = { readable: false, error: "The page data is not valid JSON.", cards: [], shards: [], decisions: {} };
  }
  var shard = "all";
  var saved = false;
  var base = (document.body.getAttribute("data-root") || "/").replace(/\/?$/, "/");

  function el(tag, className, text) {
    var node = document.createElement(tag);
    if (className) node.className = className;
    if (text != null) node.textContent = text;
    return node;
  }

  function key(card) {
    return card.shard + "\u001f" + card.id;
  }

  function decisionOf(card) {
    var map = data.decisions || {};
    return map[key(card)] || "";
  }

  function safeUrl(value) {
    try {
      var url = new URL(value);
      if (url.protocol !== "http:" && url.protocol !== "https:") return "";
      if (url.username || url.password) return "";
      return url.href;
    } catch (err) {
      return "";
    }
  }

  function verdictClass(verdict) {
    var word = String(verdict || "").toLowerCase();
    if (word === "pass" || word === "ok") return "is-pass";
    if (word === "fail" || word === "hard") return "is-fail";
    return "";
  }

  function highlight(parent, text, quote) {
    if (!text) return;
    if (!quote || text.indexOf(quote) === -1) {
      parent.appendChild(document.createTextNode(text));
      return;
    }
    var at = text.indexOf(quote);
    if (at > 0) parent.appendChild(document.createTextNode(text.slice(0, at)));
    parent.appendChild(el("mark", "", quote));
    var rest = text.slice(at + quote.length);
    if (rest) parent.appendChild(document.createTextNode(rest));
  }

  function counts(cards) {
    var kept = 0;
    var dropped = 0;
    cards.forEach(function (card) {
      var decision = decisionOf(card);
      if (decision === "approve") kept += 1;
      else if (decision === "reject") dropped += 1;
    });
    return { kept: kept, dropped: dropped, open: cards.length - kept - dropped };
  }

  function visible() {
    var cards = data.cards || [];
    if (shard === "all") return cards;
    return cards.filter(function (card) { return card.shard === shard; });
  }

  function render() {
    var y = window.scrollY;
    root.replaceChildren();
    if (data.error) root.appendChild(el("p", "review-wait", data.error));
    if (data.note) root.appendChild(el("p", "review-note", data.note));
    if (!data.readable) {
      window.scrollTo(0, y);
      return;
    }
    var cards = data.cards || [];
    var tally = counts(cards);
    root.appendChild(el(
      "p",
      "review-tally",
      tally.open + " open · " + tally.kept + " kept · " + tally.dropped + " dropped"
    ));

    var bar = el("div", "review-shards");
    bar.appendChild(shardButton("all", "All", cards.length));
    (data.shards || []).forEach(function (item) {
      bar.appendChild(shardButton(item.id, item.id, item.count));
    });
    root.appendChild(bar);

    var shown = visible();
    if (!shown.length) {
      root.appendChild(el("p", "review-wait", cards.length ? "No cards in this shard." : "No cards in this folder yet."));
      window.scrollTo(0, y);
      return;
    }
    shown.forEach(function (card) { root.appendChild(cardView(card)); });
    window.scrollTo(0, y);
  }

  function shardButton(id, label, count) {
    var button = el("button", "review-shard" + (shard === id ? " is-on" : ""), label + " · " + count);
    button.type = "button";
    button.setAttribute("data-shard", id);
    button.setAttribute("aria-pressed", shard === id ? "true" : "false");
    return button;
  }

  function cardView(card) {
    var decision = decisionOf(card);
    var view = el("section", "review-card");
    view.id = "card-" + card.shard + "-" + card.id;

    var row = el("div", "review-kicker");
    row.appendChild(el("span", "review-shard-name", card.shard));
    row.appendChild(el(
      "span",
      "review-verdict " + verdictClass(card.verdict),
      card.verdict || "no verdict"
    ));
    if (decision === "approve") row.appendChild(el("span", "review-state", "Kept"));
    if (decision === "reject") row.appendChild(el("span", "review-state", "Dropped"));
    view.appendChild(row);
    view.appendChild(el("h2", "", card.title || card.id));

    var quote = el("blockquote", "review-quote");
    if (card.quote) quote.appendChild(el("mark", "", card.quote));
    else quote.appendChild(el("mark", "is-missing", card.note || "No verbatim span on this card."));
    view.appendChild(quote);
    if (card.quoteCut) view.appendChild(el("p", "review-note", "The verbatim span was shortened for this page."));

    var url = safeUrl(card.url);
    if (url) {
      var link = el("a", "review-source", "Source");
      link.href = url;
      link.target = "_blank";
      link.rel = "noreferrer noopener";
      view.appendChild(link);
    } else {
      view.appendChild(el("p", "review-note", "No source link."));
    }

    var actions = el("div", "review-actions");
    actions.appendChild(actionButton(card, "approve", "Approve", decision === "approve"));
    actions.appendChild(actionButton(card, "reject", "Reject", decision === "reject"));
    view.appendChild(actions);
    var status = el("p", "review-status");
    status.setAttribute("data-status", key(card));
    status.setAttribute("aria-live", "polite");
    view.appendChild(status);
    view.appendChild(more(card));
    return view;
  }

  function actionButton(card, decision, label, on) {
    var button = el("button", on ? "is-on" : "", label);
    button.type = "button";
    button.setAttribute("data-decision", decision);
    button.setAttribute("data-shard", card.shard);
    button.setAttribute("data-card", card.id);
    button.setAttribute("aria-pressed", on ? "true" : "false");
    return button;
  }

  function more(card) {
    var details = el("details", "age-more review-more");
    details.appendChild(el("summary", "", "Show more"));
    var body = el("div", "review-more-body");
    line(body, "Id", card.id);
    line(body, "File", card.file);
    if (card.summary) line(body, "Summary", card.summary);
    Object.keys(card.meta || {}).forEach(function (name) {
      line(body, name.replace(/_/g, " "), card.meta[name]);
    });
    if (card.body && card.body !== card.quote) {
      var block = el("p", "review-body");
      highlight(block, card.body, card.quote);
      if (card.bodyCut) block.appendChild(document.createTextNode(" (shortened)"));
      body.appendChild(block);
    }
    (card.sources || []).forEach(function (source) {
      var href = safeUrl(source.url);
      if (!href) return;
      var link = el("a", "review-source", source.title || "Source");
      link.href = href;
      link.target = "_blank";
      link.rel = "noreferrer noopener";
      body.appendChild(link);
    });
    if (card.gate) {
      body.appendChild(el("pre", "review-gate", JSON.stringify(card.gate, null, 2)));
    }
    details.appendChild(body);
    return details;
  }

  function line(parent, label, text) {
    if (!text) return;
    var row = el("p", "review-line");
    row.appendChild(el("span", "review-line-k", label));
    row.appendChild(document.createTextNode(text));
    parent.appendChild(row);
  }

  function findCard(shardId, cardId) {
    return (data.cards || []).find(function (card) {
      return card.shard === shardId && card.id === cardId;
    });
  }

  root.addEventListener("click", function (event) {
    var shardButton = event.target.closest("[data-shard]:not([data-decision])");
    if (shardButton && root.contains(shardButton)) {
      shard = shardButton.getAttribute("data-shard") || "all";
      render();
      return;
    }
    var button = event.target.closest("[data-decision]");
    if (!button || !root.contains(button)) return;
    var card = findCard(button.getAttribute("data-shard"), button.getAttribute("data-card"));
    if (!card || button.disabled) return;
    var view = button.closest(".review-card");
    save(card, button.getAttribute("data-decision"), button, view && view.querySelector(".review-status"));
  });

  function save(card, decision, button, status) {
    button.disabled = true;
    if (status) status.textContent = "Saving…";
    fetch(base + "review/decision", {
      method: "POST",
      headers: { "content-type": "application/json", "accept": "application/json" },
      body: JSON.stringify({ shard: card.shard, card: card.id, decision: decision }),
    })
      .then(function (res) {
        return res.json().then(function (body) { return { ok: res.ok, body: body }; });
      })
      .then(function (result) {
        if (!result.ok || !result.body || result.body.ok !== true) {
          var message = (result.body && result.body.error) || "Not saved.";
          if (status) status.textContent = message;
          button.disabled = false;
          return;
        }
        if (!data.decisions) data.decisions = {};
        data.decisions[key(card)] = decision;
        saved = true;
        render();
      })
      .catch(function () {
        if (status) status.textContent = "Not saved. The dev server has to be running with GALION_CARDGEN_DIR set.";
        button.disabled = false;
      });
  }

  render();

  fetch(base + "review/data.json", { cache: "no-store", headers: { accept: "application/json" } })
    .then(function (res) { return res.ok ? res.json() : null; })
    .then(function (live) {
      if (saved || !live || !Array.isArray(live.cards)) return;
      data = live;
      render();
    })
    .catch(function () {});
})();
