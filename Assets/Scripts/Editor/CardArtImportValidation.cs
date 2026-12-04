#if UNITY_EDITOR
using System;
using System.IO;
using UnityEngine;

public static class CardArtImportValidation
{
    public static string Run()
    {
        var card = new CardDefinition { setCode = "IMPORT_TEST_" + Guid.NewGuid().ToString("N"), collectorNumberText = "1" };
        card.features.Add(new CardFeatureDefinition { faceIndex = 1 });
        string first = Path.Combine(CardImageLibrary.ExternalRoot, "2ED", "162.jpg");
        string second = Path.Combine(CardImageLibrary.ExternalRoot, "10E", "376.jpg");
        string key = card.PrintingKey;
        string official = PrintingKeyUtility.BuildImagePath(Path.Combine(CardImageLibrary.OfficialPackRoot,"zh-CN"),card.setCode.ToUpperInvariant(),"1",".jpg");
        try
        {
            string target = CardArtImportService.Import(card, first);
            Require(Convert.ToBase64String(File.ReadAllBytes(target)) == Convert.ToBase64String(File.ReadAllBytes(first)), "Source bytes changed");
            Require(CardImageLibrary.TryFindImagePath(card, 0, out var selected) && selected == target, "Custom priority");
            Require(!CardImageLibrary.TryFindImagePath(card, 0, out _, false), "Custom treated as downloaded official art");
            Require(CardImageLibrary.TryLoadFullCard(card, out var sprite) && sprite != null, "Custom image display");
            string other = CardArtImportService.Import(card, second);
            Require(other != target && CardArtImportService.List(card,0).Length == 2, "Distinct variants lost");
            Require(CardArtImportService.TryGetPath(card,0,out selected) && selected==other,"Newest not active");
            Require(CardArtImportService.Import(card,second)==other && CardArtImportService.List(card,0).Length==2,"Duplicate file added");
            bool rejected = false;
            try { CardArtImportService.Import(card, Path.Combine(PrintingKeyUtility.ApplicationRoot, "card-images.example.json")); }
            catch (InvalidDataException) { rejected = true; }
            Require(rejected && CardArtImportService.TryGetPath(card,0,out selected) && selected==other, "Invalid import replaced good art");
            CardArtImportService.Select(card,0,target);
            Require(CardImageLibrary.TryLoadFullCard(card,out sprite) && CardImageLibrary.TryGetImageSource(sprite,out var path) && path==target,"Same-frame selection stale");
            CardArtImportService.Import(card, first, 1);
            Require(CardImageLibrary.TryLoadBackFace(card, out sprite), "Back face import");
            CardArtImportService.Select(card,0,null);
            Require(!CardArtImportService.TryGetPath(card,0,out _) && CardArtImportService.List(card,0).Length==2,"Reset discarded collection");
            Require(CardArtImportService.TryGetPath(card, 1, out _), "Front removal affected back");
            Require(card.PrintingKey == key, "Rules identity changed");
            bool badFace = false;
            try { CardArtImportService.Import(card, first, 2); } catch (ArgumentOutOfRangeException) { badFace = true; }
            Require(badFace, "Invalid face accepted");
            var bolt = CardDatabaseRepository.FindByPrintingKey("2ED", "162");
            // Test recovery on a synthetic identity whose fallback is an installed real printing.
            card.oracleID = bolt.oracleID;
            Require(CardImageLibrary.TryLoadFullCard(card, out sprite) && sprite != null, "Restore base art");
            CardArtImportService.Select(card,0,other);
            Require(CardImageLibrary.TryLoadFullCard(card,out sprite) && CardImageLibrary.TryGetImageSource(sprite,out path) && path==other,"Localized fallback hid selected artwork");
            Directory.CreateDirectory(Path.GetDirectoryName(official));
            File.Copy(first,official);
            CardImageLibrary.InvalidateMissingImages();
            Require(CardImageLibrary.TryFindImagePath(card,0,out path) && path==other,"New official package hid selected artwork");
            Require(CardImageLibrary.TryFindImagePath(card,0,out path,false) && string.Equals(path,official,StringComparison.OrdinalIgnoreCase),"Package directory not discoverable");
            CardArtImportService.Select(card,0,null);
            Require(CardImageLibrary.TryLoadFullCard(card,out sprite) && CardImageLibrary.TryGetImageSource(sprite,out path)
                && string.Equals(path,official,StringComparison.OrdinalIgnoreCase) && CardArtImportService.List(card,0).Length==2,"Default did not restore exact packaged image");
            CardArtImportService.Select(card,0,other);
            Require(!CardArtImportService.Remove(card,0,official),"Official image accepted for deletion");
            Require(CardArtImportService.Remove(card,0,target) && CardArtImportService.TryGetPath(card,0,out path) && path==other,"Inactive deletion changed active variant");
            Require(CardArtImportService.Remove(card,0,other) && !CardArtImportService.TryGetPath(card,0,out _) && CardArtImportService.List(card,0).Length==0,"Active deletion failed");
            Require(CardArtImportService.TryGetPath(card,1,out _) && File.Exists(first) && File.Exists(official),"Removal affected another face or original file");
            return "PASS: selected and inactive variant deletion, protected originals, two variants, duplicate import, selected scan survives official package, exact packaged image restored, same-frame switch, invalid input preservation, back face";
        }
        finally
        {
            if (File.Exists(official)) File.Delete(official);
            if (Directory.Exists(Path.GetDirectoryName(official))) Directory.Delete(Path.GetDirectoryName(official),false);
            CardArtImportService.Select(card,0,null);
            CardArtImportService.Select(card,1,null);
            string fixture=Path.Combine(CardArtImportService.Root,card.setCode.ToUpperInvariant());
            if (Directory.Exists(fixture)) Directory.Delete(fixture,true);
        }
    }
    private static void Require(bool value, string message) { if (!value) throw new Exception(message); }
}
#endif
