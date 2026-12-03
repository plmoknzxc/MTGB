using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEngine;
using Random = System.Random;

// Offline physical booster configurations, compiled against this client's printing keys.
[Serializable]
internal sealed class SealedBoosterCatalog
{
    public Product[] products;
    private static readonly Lazy<Dictionary<string, Product>> Catalog = new(() => {
        string path = Path.Combine(Application.streamingAssetsPath, "SealedBoosters.json");
        var data = JsonUtility.FromJson<SealedBoosterCatalog>(File.ReadAllText(path));
        return data.products.ToDictionary(p => p.code, StringComparer.Ordinal);
    });

    internal static IEnumerable<Product> All => Catalog.Value.Values;
    internal static bool TryGet(string code, out Product product) => Catalog.Value.TryGetValue(code, out product);

    [Serializable]
    internal sealed class Layout
    {
        public double weight;
        public int[] draws;
    }

    [Serializable]
    internal sealed class Sheet
    {
        public int[] ids;
        public double[] weights;
        public bool balance;
    }

    [Serializable]
    internal sealed class Product
    {
        public string code, name, english, ranks;
        public int size;
        public string[] keys, lands, basics;
        public int[] colors;
        public Sheet[] sheets;
        public Layout[] layouts;
        private Dictionary<string, int> indices;

        internal bool HasPrinting(string key, out int index)
        {
            indices ??= Enumerable.Range(0, keys.Length).ToDictionary(i => keys[i], i => i, StringComparer.Ordinal);
            return indices.TryGetValue(key, out index);
        }

        internal void Draw(Random random, List<string> pack)
        {
            double ticket = random.NextDouble() * layouts.Sum(l => l.weight);
            var layout = layouts[layouts.Length - 1];
            foreach (var candidate in layouts) {
                ticket -= candidate.weight;
                if (ticket < 0) { layout = candidate; break; }
            }
            foreach (var group in layout.draws.GroupBy(id => id)) {
                var sheet = sheets[group.Key];
                var remaining = (double[])sheet.weights.Clone();
                int count = group.Count();
                // Balanced common sheets distribute their first five picks across the five colors.
                for (int n = 0; n < count; n++) {
                    int color = sheet.balance && count >= 5 && n < 5 ? 1 << n : 0;
                    double total = 0;
                    for (int i = 0; i < remaining.Length; i++)
                        if (color == 0 || colors[sheet.ids[i]] == color) total += remaining[i];
                    if (total == 0) { color = 0; total = remaining.Sum(); }
                    double roll = random.NextDouble() * total;
                    int pick = -1;
                    for (int i = 0; i < remaining.Length; i++) {
                        if (remaining[i] <= 0 || color != 0 && colors[sheet.ids[i]] != color) continue;
                        pick = i;
                        roll -= remaining[i];
                        if (roll < 0) break;
                    }
                    if (pick < 0) throw new InvalidDataException("现开抽牌槽位为空：" + code);
                    pack.Add(keys[sheet.ids[pick]]);
                    remaining[pick] = 0;
                }
            }
        }
    }
}
