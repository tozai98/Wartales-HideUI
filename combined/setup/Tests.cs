using System;
using System.IO;
using System.Linq;
class Tests {
    static void Main(){
        var root="preview-fixture";
        var dll=Path.GetFullPath("package/Photomode/dinput8.dll");
        string hl=Path.Combine(root,"hlboot.dat"),pak=Path.Combine(root,"res.pak"),dest=Path.Combine(root,"dinput8.dll");
        string clean=Setup.Hash(pak);
        var list=Directory.GetFiles(root).OrderBy(x=>x).Select(Setup.Hash).ToArray();
        Setup.Run(root,2,dll,null);
        Setup.Run(root,2,dll,s=>false);
        Setup.Check(list.SequenceEqual(Directory.GetFiles(root).OrderBy(x=>x).Select(Setup.Hash)),"Preview or cancel changed files");
        Setup.Run(root,2,dll,s=>true);
        Setup.Check(Setup.Hash(hl)==GameData.existingHash && Setup.Hash(dest)==GameData.Dll && Setup.Hash(pak)!=clean,"Installation failed");
        Setup.Run(root,2,dll,s=>{throw new Exception("Repeated install");});
        string layers=Setup.Hash(pak);
        // Produce an independent expected archive using the fixture encoder.
        Setup.Check(layers==Setup.Hash("layers-only.pak"),"Unexpected modification outside the ten layers");
        foreach(bool oldMenu in new[]{false,true}){
            File.Copy(pak+".septelle-test3.bak",pak,true);
            if(oldMenu)SeptellePak.Patch4(pak);else SeptellePak.Patch(pak);
            string oldHash=Setup.Hash(pak);
            Setup.Run(root,2,dll,null);
            Setup.Check(Setup.Hash(pak)==oldHash,"Preview changed a legacy installation");
            Setup.Run(root,2,dll,s=>true);
            Setup.Check(Setup.Hash(pak)==layers && Setup.Hash(hl)==GameData.existingHash,"Quest removal failed");
            Setup.Check(Setup.Hash(pak+".septelle-test3.bak")==clean,"Original resource backup changed");
        }
        Console.WriteLine("Test 3 and Test 4-7 archive migration: only the ten layers changed");
        Setup.Run(root,3,dll,s=>true);
        Setup.Check(Setup.Hash(hl)==GameData.originalHash && Setup.Hash(pak)==clean && Setup.Hash(dest)==GameData.Dll,"Restore failed");
        File.WriteAllText(dest,"unrelated file");
        bool blocked=false;
        try{Setup.Run(root,2,dll,s=>true);}catch(InvalidOperationException){blocked=true;}
        Setup.Check(blocked && File.ReadAllText(dest)=="unrelated file" && Setup.Hash(hl)==GameData.originalHash && Setup.Hash(pak)==clean,"Foreign DLL overwritten");
        Console.WriteLine("Preview, cancellation, install, repeat, restore and foreign DLL protection passed.");
    }
}
