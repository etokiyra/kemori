fn send_git_operation(
    events: &Sender<Event>,
    root: &Path,
    label: &'static str,
    result: Result<String, String>,
) {
    let _ = events.send(Event::GitOperation { label, result });
    let _ = events.send(Event::Git(GitInfo::detect(root)));
}

/// Execute one request and publish its event(s).
fn handle_request(
    request: Request,
    language: &LanguageService,
    events: &Sender<Event>,
    task_cancel: &Arc<AtomicBool>,
) {
    match request {
        Request::Detect { path, markers } => {
            let result = language.detect_file(&path, &markers);
            let _ = events.send(Event::Detected {
                path,
                language: result.language,
                confidence: result.confidence,
            });
        }
        Request::Diagnostics {
            path,
            language: id,
            text,
            revision,
        } => {
            let diagnostics = language.provider(id).diagnostics(&text);
            let _ = events.send(Event::Diagnostics {
                path,
                revision,
                diagnostics,
            });
        }
        Request::Format {
            path,
            language: id,
            text,
            revision,
        } => {
            let outcome = language.provider(id).format(&path, &text);
            let _ = events.send(Event::Formatted {
                path,
                revision,
                outcome,
            });
        }
        Request::WorkspaceSymbols { roots, revision } => {
            let mut symbols = Vec::new();
            for root in &roots {
                if symbols.len() >= 3000 {
                    break;
                }
                symbols.extend(language.workspace_symbols(root, 3000 - symbols.len()));
            }
            let _ = events.send(Event::WorkspaceSymbols { revision, symbols });
        }
        Request::ProjectLanguages { roots } => {
            let mut seen = Vec::new();
            for root in &roots {
                for language in language.detect_project_languages(root, PROJECT_SCAN_LIMIT) {
                    if !seen.contains(&language) {
                        seen.push(language);
                    }
                }
            }
            let languages = LanguageId::ALL
                .iter()
                .copied()
                .filter(|language| seen.contains(language))
                .collect();
            let _ = events.send(Event::ProjectLanguages(languages));
        }
        Request::ProjectDiagnostics {
            roots,
            skip,
            revision,
        } => {
            let per_root = (PROJECT_SCAN_LIMIT / roots.len().max(1)).max(1);
            let mut problems = Vec::new();
            let mut total = 0;
            for root in &roots {
                if total >= 2000 {
                    break;
                }
                let found =
                    language.project_diagnostics(root, &skip, per_root, 2000 - total);
                total += found.iter().map(|file| file.diagnostics.len()).sum::<usize>();
                problems.extend(found);
            }
            let _ = events.send(Event::ProjectDiagnostics { revision, problems });
        }
        Request::SearchProject {
            roots,
            query,
            options,
            replacement,
            revision,
        } => {
            let result = crate::search::search_roots(
                &roots,
                &query,
                &options,
                replacement.as_deref(),
                500,
            );
            let _ = events.send(Event::SearchResults { revision, result });
        }
        Request::ReplaceProject {
            roots,
            query,
            options,
            replacement,
            revision,
            skip,
        } => {
            let skip: HashSet<PathBuf> = skip.into_iter().collect();
            let result =
                crate::search::replace_roots(&roots, &query, &options, &replacement, &skip);
            let _ = events.send(Event::ProjectReplaced { revision, result });
        }
        Request::DiscoverTools => {
            let _ = events.send(Event::Tools(ToolRegistry::discover_cached()));
        }
        Request::InstallTool(tool) => {
            let result = crate::language::tools::install(tool);
            let _ = events.send(Event::ToolInstalled { tool, result });
            // Re-probe so the setup view and server startup see the new state
            // immediately.
            let _ = events.send(Event::Tools(ToolRegistry::discover_cached()));
        }
        Request::RefreshGit { root } => {
            // Routed through the pluggable command runner: local unless
            // KEMORI_REMOTE names an SSH host (an experimental, git-only seam).
            // The pre-rename KODA_REMOTE spelling still works for one release.
            let remote = std::env::var("KEMORI_REMOTE")
                .or_else(|_| std::env::var("KODA_REMOTE"))
                .ok();
            let runner = crate::remote::runner_for(remote.as_deref());
            let _ = events.send(Event::Git(GitInfo::detect_with(runner.as_ref(), &root)));
        }
        Request::GitLineMarkers {
            root,
            paths,
            revision,
        } => {
            let markers = paths
                .into_iter()
                .map(|path| {
                    let markers = crate::git::line_changes(&root, &path);
                    (path, markers)
                })
                .collect();
            let _ = events.send(Event::GitLineMarkers { revision, markers });
        }
        Request::GitDiff { root, path, staged } => {
            let resolved = match staged {
                Some(side) => crate::git::diff(&root, &path, side)
                    .map(|text| (text, side))
                    .map_err(|err| format!("Could not diff {}: {err}", path.display())),
                None => match crate::git::diff(&root, &path, false) {
                    Ok(text) if !text.is_empty() => Ok((text, false)),
                    Ok(_) => crate::git::diff(&root, &path, true)
                        .map(|text| (text, true))
                        .map_err(|err| format!("Could not diff {}: {err}", path.display())),
                    Err(err) => Err(format!("Could not diff {}: {err}", path.display())),
                },
            };
            let event = match resolved {
                Ok((text, staged)) => Event::GitDiff {
                    root,
                    path,
                    staged,
                    result: Ok(text),
                },
                Err(message) => Event::GitDiff {
                    root,
                    path,
                    staged: staged.unwrap_or(false),
                    result: Err(message),
                },
            };
            let _ = events.send(event);
        }
        Request::GitBranches { root } => {
            let result = crate::git::branches_checked(&root);
            let _ = events.send(Event::GitBranches { root, result });
        }
        Request::GitLog { root, limit } => {
            let result = crate::git::log(&root, limit);
            let _ = events.send(Event::GitLog { root, result });
        }
        Request::GitShowCommit { root, hash } => {
            let result = crate::git::show_commit(&root, &hash);
            let _ = events.send(Event::GitCommitDetails { root, hash, result });
        }
        Request::GitBlame { root, path } => {
            let result = crate::git::blame(&root, &path);
            let _ = events.send(Event::GitBlame { root, path, result });
        }
        Request::GitStashes { root } => {
            let result = crate::git::stash_list(&root);
            let _ = events.send(Event::GitStashes { root, result });
        }
        Request::GitStashPush { root, message } => {
            let result = crate::git::stash_push(&root, &message);
            send_git_operation(events, &root, "Stash", result);
        }
        Request::GitStashPop { root, index } => {
            let result = crate::git::stash_pop(&root, index);
            send_git_operation(events, &root, "Pop stash", result);
        }
        Request::GitStashApply { root, index } => {
            let result = crate::git::stash_apply(&root, index);
            send_git_operation(events, &root, "Apply stash", result);
        }
        Request::GitStashDrop { root, index } => {
            let result = crate::git::stash_drop(&root, index);
            send_git_operation(events, &root, "Drop stash", result);
        }
        Request::GitAmend { root, message } => {
            let result = crate::git::amend(&root, &message);
            send_git_operation(events, &root, "Amend commit", result);
        }
        Request::GitConflicts { root } => {
            let result = crate::git::conflicts(&root);
            let _ = events.send(Event::GitConflicts { root, result });
        }
        Request::GitResolveConflict { root, path, side } => {
            let result = crate::git::resolve_conflict(&root, &path, side);
            let _ = events.send(Event::GitConflictResolved {
                root: root.clone(),
                path,
                side,
                result,
            });
            let _ = events.send(Event::Git(GitInfo::detect(&root)));
        }
        Request::GitBranchCheckout { root, branch } => {
            let result = crate::git::checkout(&root, &branch);
            send_git_operation(events, &root, "Switch branch", result);
        }
        Request::GitBranchCreate { root, name } => {
            let result = crate::git::create_branch(&root, &name);
            send_git_operation(events, &root, "Create branch", result);
        }
        Request::GitBranchDelete { root, branch } => {
            let result = crate::git::delete_branch(&root, &branch);
            send_git_operation(events, &root, "Delete branch", result);
        }
        Request::GitApplyPatch {
            root,
            path,
            staged,
            patch,
            reverse,
            reopen,
        } => {
            let result = crate::git::apply_patch(&root, &patch, reverse, staged);
            let _ = events.send(Event::GitPatchApplied {
                root: root.clone(),
                path,
                staged,
                reverse,
                reopen,
                result,
            });
            let _ = events.send(Event::Git(GitInfo::detect(&root)));
        }
        Request::GitPush { root } => {
            send_git_operation(events, &root, "Push", crate::git::push(&root));
        }
        Request::GitPull { root } => {
            send_git_operation(events, &root, "Pull", crate::git::pull(&root));
        }
        Request::GitFetch { root } => {
            send_git_operation(events, &root, "Fetch", crate::git::fetch(&root));
        }
        Request::GithubCreate { root, name } => {
            let result = if !crate::github::available() {
                Err("GitHub CLI (gh) is not installed".to_string())
            } else if crate::github::auth_status().is_none() {
                Err("Not logged in to GitHub — run `gh auth login`".to_string())
            } else {
                crate::github::create_repo(&root, &name, false)
            };
            let _ = events.send(Event::GitOperation {
                label: "GitHub",
                result,
            });
            let _ = events.send(Event::Git(GitInfo::detect(&root)));
        }
        Request::GitCommit { root, message } => {
            let result = crate::git::commit_all(&root, &message);
            let _ = events.send(Event::GitCommitted { result });
            // Refresh so the status bar and changed-files list reflect the new
            // state immediately.
            let _ = events.send(Event::Git(GitInfo::detect(&root)));
        }
        Request::GitStage { root, path, staged } => {
            let result = if staged {
                crate::git::stage(&root, &path)
            } else {
                crate::git::unstage(&root, &path)
            };
            let _ = events.send(Event::GitStaged {
                path,
                staged,
                result,
            });
            let _ = events.send(Event::Git(GitInfo::detect(&root)));
        }
        Request::CreateProject {
            parent,
            name,
            language,
        } => {
            let outcome = crate::project::create::create(&parent, &name, language);
            let _ = events.send(Event::ProjectCreated {
                name,
                language,
                outcome,
            });
        }
        Request::RunTask { root, task } => {
            let sender = events.clone();
            let outcome = crate::task_run::run(&root, task, task_cancel, move |stream, text| {
                let _ = sender.send(Event::TaskOutput {
                    stream,
                    text: text.to_string(),
                });
            });
            let _ = events.send(Event::TaskRun(outcome));
        }
    }
}
