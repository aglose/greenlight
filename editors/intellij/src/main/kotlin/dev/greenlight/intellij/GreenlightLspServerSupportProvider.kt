package dev.greenlight.intellij

import com.intellij.execution.configurations.GeneralCommandLine
import com.intellij.openapi.project.Project
import com.intellij.openapi.vfs.VirtualFile
import com.intellij.platform.lsp.api.LspServerSupportProvider
import com.intellij.platform.lsp.api.ProjectWideLspServerDescriptor

class GreenlightLspServerSupportProvider : LspServerSupportProvider {
    override fun fileOpened(
        project: Project,
        file: VirtualFile,
        serverStarter: LspServerSupportProvider.LspServerStarter,
    ) {
        val ext = file.extension?.lowercase()
        if (ext == "kt" || ext == "kts" || ext == "xml") {
            serverStarter.ensureServerStarted(GreenlightLspServerDescriptor(project))
        }
    }
}

private class GreenlightLspServerDescriptor(project: Project) :
    ProjectWideLspServerDescriptor(project, "greenlight") {

    override fun isSupportedFile(file: VirtualFile): Boolean {
        val ext = file.extension?.lowercase()
        return ext == "kt" || ext == "kts" || ext == "xml"
    }

    override fun createCommandLine(): GeneralCommandLine {
        val bin = System.getenv("GREENLIGHT_BIN")?.takeIf { it.isNotBlank() } ?: "greenlight"
        val args = mutableListOf(bin, "lsp")
        project.basePath?.let { args.add(it) }
        return GeneralCommandLine(args)
    }
}
