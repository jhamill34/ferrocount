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

  conflicts: $ => [
    [$.transaction],
    [$.posting]
  ],

  rules: {
    source_file: $ => repeat(
      choice(
        $._newline,
        $.comment,
        $._directive
      )
    ),

    // Directives
    _directive: $ => choice(
      $.transaction,
      $.open,
      $.close,
      $.balance,
      $.pad,
      $.note,
      $.document,
      $.price,
      $.commodity,
      $.event,
      $.query,
      $.custom,
      $.option,
      $.include,
      $.plugin,
      $.pushtag,
      $.poptag
    ),

    // Transaction
    transaction: $ => seq(
      $.date,
      field('flag', $.txn_flag),
      optional(field('payee', $.txn_string)),
      optional(field('narration', $.txn_string)),
      optional($.tags_and_links),
      $._newline,
      repeat(choice(
        $.metadata,
        $.posting
      ))
    ),

    txn_flag: _$ => choice('*', '!', 'txn'),

    txn_string: _$ => token(seq(
      '"',
      repeat(choice(
        /[^"\\]/,
        seq('\\', /./)
      )),
      '"'
    )),

    tags_and_links: $ => repeat1(
      choice(
        $.tag,
        $.link
      )
    ),

    tag: _$ => token(seq('#', /[A-Za-z0-9\-_]+/)),
    link: _$ => token(seq('^', /[A-Za-z0-9\-_]+/)),

    // Open directive
    open: $ => seq(
      $.date,
      'open',
      $.account,
      optional($.currency_list),
      optional($.booking_method),
      $._newline,
      repeat($.metadata)
    ),

    currency_list: $ => sep1($.currency, ','),

    booking_method: _$ => choice(
      '"STRICT"',
      '"NONE"',
      '"AVERAGE"',
      '"FIFO"',
      '"LIFO"'
    ),

    // Close directive
    close: $ => seq(
      $.date,
      'close',
      $.account,
      $._newline,
      repeat($.metadata)
    ),

    // Balance assertion
    balance: $ => seq(
      $.date,
      'balance',
      $.account,
      $.amount,
      optional($.tolerance),
      $._newline,
      repeat($.metadata)
    ),

    tolerance: $ => seq('~', $.number),

    // Pad directive
    pad: $ => seq(
      $.date,
      'pad',
      field('account', $.account),
      field('source', $.account),
      $._newline,
      repeat($.metadata)
    ),

    // Note directive
    note: $ => seq(
      $.date,
      'note',
      $.account,
      $.txn_string,
      $._newline,
      repeat($.metadata)
    ),

    // Document directive
    document: $ => seq(
      $.date,
      'document',
      $.account,
      $.filename,
      optional($.tags_and_links),
      $._newline,
      repeat($.metadata)
    ),

    filename: _$ => token(seq(
      '"',
      repeat(/[^"]/),
      '"'
    )),

    // Price directive
    price: $ => seq(
      $.date,
      'price',
      $.currency,
      $.amount,
      $._newline,
      repeat($.metadata)
    ),

    // Commodity directive
    commodity: $ => seq(
      $.date,
      'commodity',
      $.currency,
      $._newline,
      repeat($.metadata)
    ),

    // Event directive
    event: $ => seq(
      $.date,
      'event',
      $.txn_string,
      $.txn_string,
      $._newline,
      repeat($.metadata)
    ),

    // Query directive
    query: $ => seq(
      $.date,
      'query',
      $.txn_string,
      $.txn_string,
      $._newline,
      repeat($.metadata)
    ),

    // Custom directive
    custom: $ => seq(
      $.date,
      'custom',
      $.txn_string,
      repeat(choice(
        $.account,
        $.txn_string,
        $.date,
        $.number,
        $.amount,
        $.currency
      )),
      $._newline,
      repeat($.metadata)
    ),

    // Option directive
    option: $ => seq(
      'option',
      $.txn_string,
      $.txn_string,
      $._newline
    ),

    // Include directive
    include: $ => seq(
      'include',
      $.filename,
      $._newline
    ),

    // Plugin directive
    plugin: $ => seq(
      'plugin',
      $.txn_string,
      optional($.txn_string),
      $._newline
    ),

    // Tag stack directives
    pushtag: $ => seq(
      'pushtag',
      $.tag,
      $._newline
    ),

    poptag: $ => seq(
      'poptag',
      $.tag,
      $._newline
    ),

    // Posting
    posting: $ => seq(
      $._indent,
      optional(field('flag', $.posting_flag)),
      $.account,
      optional($.amount),
      optional($.cost_spec),
      optional($.price_annotation),
      $._newline,
      repeat($.metadata)
    ),

    posting_flag: _$ => choice('*', '!'),

    cost_spec: $ => choice(
      seq('{', optional($.cost_comp_list), '}'),
      seq('{{', optional($.cost_comp_list), '}}')
    ),

    cost_comp_list: $ => sep1($.cost_comp, ','),

    cost_comp: $ => choice(
      $.amount,
      $.date,
      $.txn_string
    ),

    price_annotation: $ => choice(
      seq('@', $.amount),
      seq('@@', $.amount)
    ),

    // Metadata
    metadata: $ => seq(
      $._indent,
      $.metadata_key,
      ':',
      $.metadata_value,
      $._newline
    ),

    metadata_key: _$ => /[a-z][a-zA-Z0-9\-_]*/,

    metadata_value: $ => choice(
      $.txn_string,
      $.account,
      $.currency,
      $.date,
      $.tag,
      $.number,
      $.amount,
      $.bool
    ),

    bool: _$ => choice('TRUE', 'FALSE'),

    // Core components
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

    amount: $ => prec(1, seq(
      $.number,
      $.currency
    )),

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

    currency: _$ => token(/[A-Z][A-Z0-9'._\-]{0,23}/),

    _indent: _$ => token(prec(1, /[ ]{2}/)),
    _newline: _$ => token(/\r?\n/),
  }
});

// Helper function for comma-separated lists
function sep1(rule, separator) {
  return seq(rule, repeat(seq(separator, rule)));
}
