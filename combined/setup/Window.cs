using System;
using System.IO;
using System.Windows.Forms;
using System.Drawing;
using System.Threading.Tasks;

sealed class Installer : Form {
    TextBox folder=new TextBox(),details=new TextBox();
    ComboBox action=new ComboBox();
    Button browse=new Button(),preview=new Button(),apply=new Button();
    CheckBox paths=new CheckBox();
    bool working;
    string payload=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"Photomode","dinput8.dll");
    [STAThread] static void Main(){
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        Application.Run(new Installer());
    }
    Installer(){
        Text="Wartales   |   Photomode + DevMenu   •   Test 9";
        Font=new Font("Segoe UI",10);StartPosition=FormStartPosition.CenterScreen;
        ClientSize=new Size(780,490);MinimumSize=new Size(650,460);
        var grid=new TableLayoutPanel{Dock=DockStyle.Fill,Padding=new Padding(18),ColumnCount=3,RowCount=6};
        grid.ColumnStyles.Add(new ColumnStyle(SizeType.Percent,100));
        for(int i=0;i<2;i++)grid.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute,142));
        foreach(int n in new[]{46,38,44,40,0,49})grid.RowStyles.Add(new RowStyle(n==0?SizeType.Percent:SizeType.Absolute,n==0?100:n));
        Controls.Add(grid);
        var title=new Label{Text="Wartales   /   Combined Test 9",Font=new Font("Segoe UI",16,FontStyle.Bold),Dock=DockStyle.Fill};
        grid.Controls.Add(title,0,0);grid.SetColumnSpan(title,3);
        folder.Dock=DockStyle.Fill;grid.Controls.Add(folder,0,1);grid.SetColumnSpan(folder,2);
        string root=AppDomain.CurrentDomain.BaseDirectory;
        string steam=@"D:\Steam\steamapps\common\Wartales";
        if(File.Exists(Path.Combine(root,"hlboot.dat"))) folder.Text=root;
        else if(File.Exists(Path.Combine(steam,"hlboot.dat"))) folder.Text=steam;
        browse.Text="Spielordner …";browse.Dock=DockStyle.Fill;grid.Controls.Add(browse,2,1);
        browse.Click+=delegate{using(var b=new FolderBrowserDialog{Description="Wartales-Ordner mit hlboot.dat und res.pak",SelectedPath=folder.Text,ShowNewFolderButton=false})if(b.ShowDialog(this)==DialogResult.OK)folder.Text=b.SelectedPath;};
        action.DropDownStyle=ComboBoxStyle.DropDownList;action.Dock=DockStyle.Fill;
        action.Items.AddRange(new object[]{"1   Kombiniert – Entwickleroption bei Spielstart","2   Kombiniert – bestehender Einzelspieler-Spielstand","3   Originale Spieldaten wiederherstellen – Photomode behalten","4   DevMenu v0.18 – Entwickleroption bei Spielstart","5   DevMenu v0.18 – dauerhaft aktiv im Einzelspieler"});
        action.SelectedIndex=1;grid.Controls.Add(action,0,2);grid.SetColumnSpan(action,3);
        paths.Text="Alte Pfadquests ab Stufe 3 aktivieren   (ohne Häkchen = Test 8)";
        paths.Checked=true;paths.Dock=DockStyle.Fill;
        grid.Controls.Add(paths,0,3);grid.SetColumnSpan(paths,3);
        paths.CheckedChanged+=delegate{details.Clear();};
        details.Multiline=true;details.ReadOnly=true;details.ScrollBars=ScrollBars.Both;details.WordWrap=false;
        details.Font=new Font("Consolas",9);details.BackColor=Color.White;details.Dock=DockStyle.Fill;
        grid.Controls.Add(details,0,4);grid.SetColumnSpan(details,3);
        preview.Text="Nur prüfen";apply.Text="Weiter …";
        grid.Controls.Add(preview,1,5);grid.Controls.Add(apply,2,5);
        preview.Dock=apply.Dock=DockStyle.Fill;
        preview.Click+=delegate{Run(false);};apply.Click+=delegate{Run(true);};
        FormClosing+=(s,e)=>{if(working)e.Cancel=true;};
        folder.TextChanged+=delegate{details.Clear();};action.SelectedIndexChanged+=delegate{details.Clear();paths.Enabled=action.SelectedIndex<2;};
        details.Text="Wartales schließen und eine Spielstandkopie verwenden.\r\n\r\nNur prüfen erstellt temporäre Kopien und zeigt die geplanten Änderungen.\r\nWeiter fragt vor dem Ersetzen von Dateien nach deiner Bestätigung.";
    }
    async void Run(bool write){
        if(working)return;
        string path=folder.Text.Trim();int mode=action.SelectedIndex+1;
        if(!Directory.Exists(path)){details.Text="Bitte den Wartales-Ordner auswählen.";return;}
        bool level=paths.Checked && mode<=2;paths.Enabled=false;
        working=true;folder.Enabled=action.Enabled=browse.Enabled=preview.Enabled=apply.Enabled=false;
        details.Text="Dateien werden geprüft. Die Archivprüfung kann einige Minuten dauern …";
        Func<string,bool> confirm=plan=>(bool)Invoke(new Func<bool>(()=> {
            details.Text=plan;
            return MessageBox.Show(this,action.Text+"\r\n\r\n"+plan+"\r\nDiese Änderungen anwenden?",Text,MessageBoxButtons.YesNo,MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)==DialogResult.Yes;
        }));
        try{details.Text=await Task.Run(()=>Setup.Run(path,mode,payload,write?confirm:null,level));}
        catch(Exception ex){details.Text="Vorgang gestoppt.\r\n\r\n"+ex.Message;}
        finally{working=false;paths.Enabled=mode<=2;folder.Enabled=action.Enabled=browse.Enabled=preview.Enabled=apply.Enabled=true;}
    }
}
