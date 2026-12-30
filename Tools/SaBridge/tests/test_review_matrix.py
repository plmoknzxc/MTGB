from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from review_matrix import followups, samples, validate_logs
from review_queue import partition
from review_probe import observed, reason


class ReviewTests(unittest.TestCase):
    def test_last_partial_pair_and_followup(self):
        rows = dict(a='A', b='B', c='C', m='Mana Confluence', u='Memnite', r='Runeclaw Bear')
        [(deck, watch)] = list(samples({'A','B','C'}, rows, 173))
        self.assertEqual(set(watch.split()), set('abc'))
        for seat in '12':
            self.assertEqual(sum(int(line.split()[-1]) for line in deck.splitlines() if line.startswith(seat)), 44)
        [(extra, key)] = list(followups({'B'}, rows))
        self.assertEqual(key, 'b')
        self.assertIn('1 main b 12\n', extra)

    def test_both_seats_and_identical_trace_required(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            win, linux = [root/f'{s}0.txt' for s in ('win','linux')]
            trace = ''.join('819 '+side+' '+'1'*64+' {"stack":["a"],"battlefield":["b"]}\n'
                            for side in ('normal','reversed'))
            win.write_text(trace)
            linux.write_text(trace)
            self.assertEqual(validate_logs(root,0,'a b c',[819]),set('ab'))
            with self.assertRaises(ValueError):
                validate_logs(root,0,'a',[819])
            for malformed in (trace.splitlines()[0],trace.replace('111','222'),trace.replace('reversed','normal')):
                linux.write_text(malformed)
                with self.assertRaises(ValueError):
                    validate_logs(root,0,'a b c',[819])

    def test_diagnostic_requires_both_seats_and_exact_card(self):
        lines = ['819 '+side+' '+'b'*64+' {"stack":'+cards+',"battlefield":[]}'
                 for side,cards in (('normal','[]'),('reversed','["M12/27"]'))]
        self.assertEqual(observed(lines,"M12/27"),1)
        with self.assertRaises(ValueError):
            observed(lines[:1],"M12/27")
        with self.assertRaises(ValueError):
            observed(lines,"M12/26")
        self.assertEqual(reason("pending, purpose: LoopRepeat, min: 0"),"循环次数选择")

    def test_preserve_pending_ids_and_checksums(self):
        a,b,c = [dict(编号=str(i),英文名=n,脚本指纹=n*64) for i,n in enumerate('abc',17)]
        old = dict(cards={},checks={})
        new = dict(cards={'a':'a'*64},checks={})
        self.assertEqual(partition([a,b,c],[b],old,new),([a],[c],[b]))
        for invalid in ([a,a,c], [dict(a,脚本指纹='x'),b,c], [a,c]):
            with self.assertRaises(ValueError):
                partition(invalid,[b],old,new)
