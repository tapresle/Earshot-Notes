import { invoke } from "@tauri-apps/api/core";

export interface VocabularyTerm {
  term: string;
  heardAs: string[];
}

export interface SavedVocabulary {
  terms: VocabularyTerm[];
  updated: number;
}

export const vocabularyApi = {
  vocabulary: () => invoke<VocabularyTerm[]>("vocabulary"),
  setVocabulary: (terms: VocabularyTerm[]) => invoke<SavedVocabulary>("set_vocabulary", { terms }),
};
