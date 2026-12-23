       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 A PIC 9 VALUE 2.
       PROCEDURE DIVISION.
       MAIN-PARA.
           IF A NOT= 3
               DISPLAY "not three"
           END-IF
           IF A NOT> 3
               DISPLAY "not more"
           END-IF
           STOP RUN.
