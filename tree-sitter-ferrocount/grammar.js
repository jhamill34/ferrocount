/**
 * @file Ferrocount grammar for tree-sitter
 * @author Joshua Hamill <joshrasmussen34@gmail.com>
 * @license MIT
 */

/// <reference types="tree-sitter-cli/dsl" />
// @ts-check

export default grammar({
  name: "ferrocount",

  extras: _$ => [/\s/],

  rules: {
    source_file: $ => repeat(
      choice(
        $.date,
        $.comment,
      )
    ),
    date: _$ => /\d{4}[-/]\d{2}[-/]\d{2}/,
    comment: _$ => /;.*/
  }
});
