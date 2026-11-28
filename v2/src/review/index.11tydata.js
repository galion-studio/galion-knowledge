"use strict";

const { loadPublic } = require("./io");

function cardgenDir() {
  return (process.env.GALION_CARDGEN_DIR || "").trim();
}

function safeReview() {
  if (!cardgenDir()) return null;
  try {
    return loadPublic(cardgenDir());
  } catch {
    return {
      dirSet: true,
      readable: false,
      error: "The card folder could not be read.",
      note: "",
      shards: [],
      cards: [],
      decisions: {},
    };
  }
}

module.exports = {
  eleventyComputed: {
    permalink: () => (cardgenDir() ? "/review/index.html" : false),
    review: () => safeReview(),
  },
};
