/**
 * @file Ferrocount grammar for tree-sitter
 * @author Joshua Hamill <joshrasmussen34@gmail.com>
 * @license MIT
 */

/// <reference types="tree-sitter-cli/dsl" />
// @ts-check

export default grammar({
  name: "ferrocount",

  extras: _$ => [/[ \t]/],

  rules: {
    source_file: $ => repeat(
      choice(
        $._newline,
        $.date,
        $.comment,
        $.posting
      )
    ),

    posting: $ => seq(
      $._indent,
      $.account,
      optional($.amount),
      $._newline
    ),

    date: _$ => /\d{4}[-/]\d{2}[-/]\d{2}/,
    comment: _$ => /;.*/,

    account: $ => seq(
      field('root', $.account_root),
      repeat(seq(':', $.account_component))
    ),
    account_root: _$ => choice(
      'Dividends',
      'Expenses',
      'Assets',
      'Liabilities',
      'Equity',
      'Revenue',
      'Income'
    ),
    account_component: _$ => token(/[A-Z][a-zA-Z0-9\-]*/),

    amount: $ => seq(
      $.number,
      $.currency
    ),
    number: _$ => token(
      seq(
        optional('-'),
        /[0-9]+/,
        optional(seq(
          '.',
          /[0-9]+/
        ))
      )
    ),
    currency: _$ => token(/[A-Z0-9]{3,12}/),

    _indent: _$ => token(prec(1, /[ ]{2}/)),
    _newline: _$ => token(/\r?\n/),
  }
});
