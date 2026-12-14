fn main() {
    // Instalador oficial do WebView2 embutido no launcher (o GitHub baixa da Microsoft no build). Em
    // compilacao local sem o arquivo, cria um vazio: o launcher so mostra o aviso com o link da Microsoft.
    let instalador = std::path::Path::new("MicrosoftEdgeWebview2Setup.exe");
    if !instalador.exists() {
        let _ = std::fs::write(instalador, []);
    }
    println!("cargo:rerun-if-changed=MicrosoftEdgeWebview2Setup.exe");
    // O launcher roda como administrador (um pedido do Windows ao abrir), igual aos launchers de outros
    // servidores: assim o jogo abre sem nenhuma janela pedindo permissão e o anticheat instala o serviço dele.
    let manifesto = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*" />
    </dependentAssembly>
  </dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="requireAdministrator" uiAccess="false" />
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>"#;
    let windows = tauri_build::WindowsAttributes::new().app_manifest(manifesto);
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)).expect("falha ao preparar a compilação");
}
