#!/usr/bin/env perl
# SPDX-License-Identifier: Apache-2.0 OR MIT
# Perl 5.44 stdlib-only workloads for Study 19 dev-scripting benchmarks.

use strict;
use warnings;
use JSON::PP qw(decode_json);

my $mode = $ARGV[0] // 'noop';

if ($mode eq 'noop') {
    exit 0;
} elsif ($mode eq 'subproc') {
    my $n = $ARGV[1] // 50;
    for (1 .. $n) {
        my $rc = system('/usr/bin/true');
        die "true failed" if $rc != 0;
    }
} elsif ($mode eq 'tsv') {
    open my $fh, '<', $ARGV[1] or die $!;
    my @vals;
    my $sum = 0.0;
    while (my $line = <$fh>) {
        my @cols = split /\t/, $line, 4;
        if (defined $cols[2]) {
            my $v = 0.0 + $cols[2];
            push @vals, $v;
            $sum += $v;
        }
    }
    close $fh;
    @vals = sort { $a <=> $b } @vals;
    my $n = scalar @vals;
    printf "%.1f %.1f %.1f %.1f\n",
        $sum / $n,
        $vals[int($n / 2)],
        $vals[int(($n * 95) / 100)],
        $vals[int(($n * 99) / 100)];
} elsif ($mode eq 'jsonl') {
    open my $fh, '<', $ARGV[1] or die $!;
    my @vals;
    my $sum = 0.0;
    while (my $line = <$fh>) {
        my $obj = decode_json($line);
        my $v = 0.0 + $obj->{ns};
        push @vals, $v;
        $sum += $v;
    }
    close $fh;
    @vals = sort { $a <=> $b } @vals;
    my $n = scalar @vals;
    printf "%.1f %.1f %.1f %.1f\n",
        $sum / $n,
        $vals[int($n / 2)],
        $vals[int(($n * 95) / 100)],
        $vals[int(($n * 99) / 100)];
} else {
    die "unsupported mode: $mode\n";
}
